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
	Status, Next, Kind, Owner *string
	IfMatch                   string
	AddFields, DryRun         bool
}

type slot struct {
	row        int
	start, end int
	chinese    bool
	table      bool
}

// Only replace the value span. Preserve indentation, bold labels, table
// delimiters, trailing whitespace, mixed newline styles and the entire body.
func slots(lines []string, c Change) (map[string]slot, int, error) {
	result := map[string]slot{}
	boundary := len(lines)
	for i, line := range lines {
		s := strings.TrimSpace(strings.TrimPrefix(line, "\uFEFF"))
		if endOfHeader(s) {
			boundary = i
			break
		}
		var key, value string
		var offset int
		table := strings.HasPrefix(s, "|")
		if m := fieldLine.FindStringSubmatch(s); m != nil {
			key, value = m[1], m[2]
			offset = len(s) - len(value)
		} else if table {
			inner := strings.Trim(s, "|")
			key, value, _ = strings.Cut(inner, "|")
			offset = strings.Index(s, inner) + len(inner) - len(value)
		} else {
			continue
		}
		key = strings.ToLower(strings.TrimSpace(key))
		field := ""
		switch key {
		case "当前状态", "状态", "status":
			field = "status"
		case "kind":
			if c.Kind == nil {
				continue
			}
			field = "kind"
		case "owner", "负责人":
			if c.Owner == nil {
				continue
			}
			field = "owner"
		case "下一步", "next":
			field = "next"
		default:
			continue
		}
		if _, ok := result[field]; ok {
			return nil, 0, i18n.Errorf("duplicate %s fields; review the card", "%s 字段重复，请核对任务卡", field)
		}
		if table && (!strings.Contains(strings.Trim(s, "|"), "|") || strings.Contains(value, "|")) {
			return nil, 0, i18n.Errorf("ambiguous table field", "无法确定表格字段")
		}
		start := strings.Index(line, s) + offset
		end := start + len(value)
		if strings.TrimSpace(value) != "" {
			start += len(value) - len(strings.TrimLeftFunc(value, unicode.IsSpace))
			end = start + len(strings.TrimSpace(value))
		}
		result[field] = slot{i, start, end, key != field, table}
	}
	return result, boundary, nil
}

var chineseStatus = map[string]string{"planned": "计划中", "active": "进行中", "review": "待评审", "blocked": "受阻", "done": "已完成"}

func (w *Workspace) edit(body string, c Change) (string, error) {
	if c.Status == nil && c.Next == nil && c.Kind == nil && c.Owner == nil {
		return "", i18n.Errorf("provide --status, --next, --kind or --owner", "请指定 --status、--next、--kind 或 --owner")
	}
	if c.Status != nil && chineseStatus[*c.Status] == "" {
		return "", i18n.Errorf("invalid status; choose planned, active, blocked, review or done", "状态无效，请使用 planned、active、blocked、review 或 done")
	}
	for key, value := range map[string]*string{"next": c.Next, "kind": c.Kind, "owner": c.Owner} {
		if value != nil && (!utf8.ValidString(*value) || strings.ContainsAny(*value, "\r\n\x00")) {
			return "", i18n.Errorf("%s must be a single UTF-8 line", "%s 必须是单行 UTF-8 文本", key)
		}
	}
	old, err := parse(strings.NewReader(body), w.StatusAliases)
	if err != nil {
		return "", err
	}
	bom := ""
	if strings.HasPrefix(body, "\uFEFF") {
		bom = "\uFEFF"
		body = strings.TrimPrefix(body, bom)
	}
	lines := strings.SplitAfter(body, "\n")
	fields, boundary, err := slots(lines, c)
	if err != nil {
		return "", err
	}
	if v, ok := fields["status"]; ok {
		val := lines[v.row][v.start:v.end]
		if old.Status == "unknown" || (c.Status != nil && standard[val] == "" && w.StatusAliases[val] == "") {
			return "", i18n.Errorf("ambiguous or narrative status; separate the note from the status before updating", "无法确认状态，请将说明与状态分开后再更新")
		}
	}
	eol := "\n"
	if strings.Contains(body, "\r\n") {
		eol = "\r\n"
	}
	var add strings.Builder
	for _, item := range []struct {
		key, label string
		value      *string
	}{
		{"status", "- 当前状态：", c.Status},
		{"next", "- 下一步：", c.Next},
		{"kind", "- Kind: ", c.Kind},
		{"owner", "- Owner: ", c.Owner},
	} {
		key, value := item.key, item.value
		if value == nil {
			continue
		}
		v, exists := fields[key]
		val := strings.TrimSpace(*value)
		if !exists {
			if !c.AddFields && !c.DryRun {
				return "", i18n.Errorf("missing %s; preview with --dry-run, confirm with --add-fields", "缺少 %s，请先用 --dry-run 预览，再用 --add-fields 确认添加", key)
			}
			if key == "status" {
				val = chineseStatus[val]
			}
			fmt.Fprint(&add, item.label+val+eol)
			continue
		}
		if v.chinese && key == "status" {
			val = chineseStatus[val]
		}
		if v.table && strings.Contains(val, "|") {
			return "", i18n.Errorf("table value cannot contain |", "表格字段不能包含 |")
		}
		line := lines[v.row]
		if v.start == v.end && !v.chinese && val != "" && strings.HasSuffix(line[:v.start], ":") {
			val = " " + val
		}
		lines[v.row] = line[:v.start] + val + line[v.end:]
	}
	head := strings.Join(lines[:boundary], "")
	if add.Len() > 0 {
		if head != "" && !strings.HasSuffix(head, "\n") {
			head += eol
		}
		head += add.String() + eol
	}
	result := bom + head + strings.Join(lines[boundary:], "")
	updated, err := parse(strings.NewReader(result), w.StatusAliases)
	if err != nil {
		return "", err
	}
	if c.Status != nil && updated.Status != *c.Status ||
		c.Kind != nil && updated.Kind != strings.TrimSpace(*c.Kind) ||
		c.Owner != nil && updated.Owner != strings.TrimSpace(*c.Owner) {
		return "", i18n.Errorf("updated header did not round-trip", "更新后的卡头无法按原值读回")
	}
	return result, nil
}

func (w *Workspace) Update(id string, c Change) (Detail, error) {
	dir, err := w.taskPath(id)
	if err != nil {
		return Detail{}, err
	}
	if err := w.checkFile(dir + "/TASK.md"); err != nil {
		return Detail{}, err
	}
	// The exclusive, same-directory staging file doubles as a per-task lock.
	lock := dir + "/.wk-update.lock"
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
	result, err := w.edit(d.Body, c)
	if err != nil {
		return Detail{}, err
	}
	t, err := parse(strings.NewReader(result), w.StatusAliases)
	if err != nil {
		return Detail{}, err
	}
	t.locate(id, dir)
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
