package workspace

import (
	"fmt"
	"os"
	"strings"
	"unicode"
	"unicode/utf8"

	"github.com/desk703/workspace-kit/internal/i18n"
)

type Change struct {
	Status, Next, Owner, Parent, Domain, Related, Repos, TaskCopies *string
	IfMatch                                                         string
	DryRun                                                          bool
}

var chineseStatus = map[string]string{"planned": "计划中", "active": "进行中", "review": "待评审", "blocked": "受阻", "done": "已完成"}

func (w *Workspace) Update(id string, c Change) (Detail, error) {
	if !c.DryRun {
		unlock, err := w.lock()
		if err != nil {
			return Detail{}, err
		}
		defer unlock()
	}
	dir, err := cardDir(id, false)
	if err != nil {
		return Detail{}, err
	}
	if err := w.checkFile(dir + "/TASK.md"); err != nil {
		return Detail{}, err
	}
	// The exclusive, same-directory staging file doubles as a per-task lock.
	lock := dir + "/.wk-update.lock"
	if w.excluded(lock) {
		return Detail{}, errExcluded
	}
	var f *os.File
	if !c.DryRun {
		var err error
		f, err = w.root.OpenFile(lock, os.O_WRONLY|os.O_CREATE|os.O_EXCL, 0600)
		if err != nil {
			return Detail{}, i18n.Errorf("cannot lock task (check for an active writer): %w", "无法锁定任务，请检查是否有其他进程正在写入。%w", err)
		}
		defer func() {
			if f != nil {
				f.Close()
				w.root.Remove(lock)
			}
		}()
	}
	d, err := w.Detail(id, true, false)
	if err != nil {
		return Detail{}, err
	}
	if c.IfMatch != "" && d.Revision != c.IfMatch {
		return Detail{}, i18n.Errorf("stale revision; read the task again", "任务版本已过期，请重新读取任务卡")
	}
	result, err := edit(d.Body, c, nil)
	if err != nil {
		return Detail{}, err
	}
	t, err := parse(strings.NewReader(result))
	if err != nil {
		return Detail{}, err
	}
	t.ID, t.Path = id, dir+"/TASK.md"
	if err = w.references(t); err != nil {
		return Detail{}, err
	}
	d.Task = t
	if c.DryRun {
		d.Body = result
		return d, nil
	}
	st, err := w.root.Lstat(t.Path)
	if err != nil {
		return Detail{}, err
	}
	if !st.Mode().IsRegular() || st.Mode().Perm()&0222 == 0 {
		return Detail{}, i18n.Errorf("card is not a writable regular file", "任务卡必须是可写的普通文件")
	}
	if err = f.Chmod(st.Mode().Perm()); err != nil {
		return Detail{}, err
	}
	if _, err = f.WriteString(result); err != nil {
		return Detail{}, err
	}
	if err = f.Sync(); err != nil {
		return Detail{}, err
	}
	if err = f.Close(); err != nil {
		return Detail{}, err
	}
	latest, err := w.document(t.Path)
	if err != nil {
		return Detail{}, err
	}
	if latest != d.Body {
		return Detail{}, i18n.Errorf("task changed during update; read it again", "更新时任务卡已发生变化，请重新读取")
	}
	if err = w.root.Rename(lock, t.Path); err != nil {
		return Detail{}, err
	}
	f = nil
	d.Body = ""
	d.Revision = revision(result)
	return d, nil
}

// Edit only recognized header fields. Leave all other bytes, including the
// original EOL style, user notes and the document body intact.
func edit(body string, c Change, kind *string) (string, error) {
	update := map[string]*string{"status": c.Status, "next": c.Next, "kind": kind, "owner": c.Owner, "domain": c.Domain, "parent": c.Parent, "related": c.Related, "repos": c.Repos, "task copies": c.TaskCopies}
	if c.Status != nil && chineseStatus[*c.Status] == "" {
		return "", fmt.Errorf("invalid status %q", *c.Status)
	}
	changed := false
	for key, v := range update {
		if v != nil {
			changed = true
			if !utf8.ValidString(*v) || strings.IndexFunc(*v, unicode.IsControl) >= 0 {
				return "", fmt.Errorf("%s must be single line", key)
			}
		}
	}
	if !changed {
		return "", fmt.Errorf("no changes supplied")
	}
	lines := strings.SplitAfter(body, "\n")
	eol := "\n"
	if strings.Contains(body, "\r\n") {
		eol = "\r\n"
	}
	var out strings.Builder
	for i, line := range lines {
		if endOfHeader(strings.TrimSpace(line)) {
			for _, key := range fields {
				if v := update[key]; v != nil {
					fmt.Fprintf(&out, "- %s: %s%s", key, strings.TrimSpace(*v), eol)
				}
			}
			out.WriteString(strings.Join(lines[i:], ""))
			return out.String(), nil
		}
		key, old := field(line)
		if v := update[key]; v != nil {
			val := strings.TrimSpace(*v)
			if key == "status" && strings.Contains(line, "当前状态") {
				val = chineseStatus[val]
			}
			raw := strings.TrimRight(line, "\r\n")
			prefix := strings.TrimSuffix(strings.TrimSpace(raw), old)
			if strings.HasSuffix(prefix, ":") && val != "" {
				prefix += " "
			}
			out.WriteString(raw[:len(raw)-len(strings.TrimLeft(raw, " \t"))] + prefix + val + line[len(raw):])
			delete(update, key)
		} else {
			out.WriteString(line)
		}
	}
	for _, key := range fields {
		if v := update[key]; v != nil {
			fmt.Fprintf(&out, "%s- %s: %s", eol, key, strings.TrimSpace(*v))
		}
	}
	return out.String(), nil
}
