package workspace

import (
	"errors"
	"fmt"
	"os"
	"path"
	"strings"
	"unicode"
	"unicode/utf8"
)

type Change struct {
	Status, Next      *string
	IfMatch           string
	AddFields, DryRun bool
}

type slot struct {
	row        int
	start, end int
	chinese    bool
	table      bool
}

// Only replace the value span. Preserve indentation, bold labels, table
// delimiters, trailing whitespace, mixed newline styles and the entire body.
func slots(lines []string) (map[string]slot, int, error) {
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
		case "下一步", "next":
			field = "next"
		default:
			continue
		}
		if _, ok := result[field]; ok {
			return nil, 0, fmt.Errorf("duplicate %s fields; review the card", field)
		}
		if table && (!strings.Contains(strings.Trim(s, "|"), "|") || strings.Contains(value, "|")) {
			return nil, 0, errors.New("ambiguous table field")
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
	if c.Status == nil && c.Next == nil {
		return "", errors.New("provide --status or --next")
	}
	if c.Status != nil && chineseStatus[*c.Status] == "" {
		return "", errors.New("invalid status; choose planned, active, blocked, review or done")
	}
	if c.Next != nil && (!utf8.ValidString(*c.Next) || strings.ContainsAny(*c.Next, "\r\n\x00")) {
		return "", errors.New("next must be a single UTF-8 line")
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
	fields, boundary, err := slots(lines)
	if err != nil {
		return "", err
	}
	if v, ok := fields["status"]; ok {
		val := lines[v.row][v.start:v.end]
		if old.Status == "unknown" || (c.Status != nil && standard[val] == "" && w.StatusAliases[val] == "") {
			return "", errors.New("ambiguous or narrative status; separate the note from the status before updating")
		}
	}
	eol := "\n"
	if strings.Contains(body, "\r\n") {
		eol = "\r\n"
	}
	var add strings.Builder
	for _, key := range []string{"status", "next"} {
		value := c.Status
		if key == "next" {
			value = c.Next
		}
		if value == nil {
			continue
		}
		v, exists := fields[key]
		val := strings.TrimSpace(*value)
		if !exists {
			if !c.AddFields && !c.DryRun {
				return "", fmt.Errorf("missing %s; preview with --dry-run, confirm with --add-fields", key)
			}
			if key == "status" {
				fmt.Fprint(&add, "- 当前状态："+chineseStatus[val]+eol)
			} else {
				fmt.Fprint(&add, "- 下一步："+val+eol)
			}
			continue
		}
		if v.chinese && key == "status" {
			val = chineseStatus[val]
		}
		if v.table && strings.Contains(val, "|") {
			return "", errors.New("table value cannot contain |")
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
	if c.Status != nil && updated.Status != *c.Status {
		return "", errors.New("updated header did not round-trip")
	}
	return result, nil
}

func (w *Workspace) Update(id string, c Change) (Detail, error) {
	if !w.accept(id) {
		return Detail{}, errors.New("invalid or excluded task")
	}
	dir := path.Join(w.taskDir(), id)
	if err := w.directory(dir, false); err != nil {
		return Detail{}, err
	}
	// The exclusive, same-directory staging file doubles as a per-task lock.
	lock := dir + "/.wk-update.lock"
	var f *os.File
	if !c.DryRun {
		var err error
		f, err = w.root.OpenFile(lock, os.O_WRONLY|os.O_CREATE|os.O_EXCL, 0600)
		if err != nil {
			return Detail{}, fmt.Errorf("cannot lock task (check for an active writer): %w", err)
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
		return Detail{}, errors.New("stale revision; read the task again")
	}
	result, err := w.edit(d.Body, c)
	if err != nil {
		return Detail{}, err
	}
	t, err := parse(strings.NewReader(result), w.StatusAliases)
	if err != nil {
		return Detail{}, err
	}
	t.ID, t.Path = id, d.Task.Path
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
		return Detail{}, errors.New("card is not a writable regular file")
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
		return Detail{}, errors.New("task changed during update; read it again")
	}
	if err = w.root.Rename(lock, t.Path); err != nil {
		return Detail{}, err
	}
	f = nil
	d.Body = ""
	d.Revision = revision(result)
	return d, nil
}
