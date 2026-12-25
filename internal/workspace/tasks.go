package workspace

import (
	"bufio"
	"errors"
	"fmt"
	"io"
	"io/fs"
	"path"
	"regexp"
	"slices"
	"strings"
	"unicode"
	"unicode/utf8"

	"github.com/desk703/workspace-kit/internal/i18n"
)

var States = []string{"active", "blocked", "review", "planned", "done"}
var standard = map[string]string{
	"active": "active", "blocked": "blocked", "review": "review", "planned": "planned", "done": "done",
	"进行中": "active", "受阻": "blocked", "待评审": "review", "计划中": "planned", "已完成": "done",
}

type Task struct {
	TaskCopies []string `json:"taskCopies,omitempty"`
	ID         string   `json:"id"`
	Domain     string   `json:"domain,omitempty"`
	Related    []string `json:"relatedDomains,omitempty"`
	Repos      []string `json:"repositories,omitempty"`
	Archived   bool     `json:"archived,omitempty"`
	ParentID   string   `json:"parentId,omitempty"`
	Kind       string   `json:"kind,omitempty"`
	Owner      string   `json:"owner,omitempty"`
	Path       string   `json:"path"`
	Title      string   `json:"title"`
	Status     string   `json:"status"`
	Next       string   `json:"next,omitempty"`
}

// Bound text from task cards before displaying it in the terminal or JSON.
func brief(s string) string {
	r := []rune(strings.Map(func(c rune) rune {
		if unicode.IsControl(c) {
			return ' '
		}
		return c
	}, strings.TrimSpace(s)))
	if len(r) > 100 {
		return string(r[:99]) + "…"
	}
	return string(r)
}

func endOfHeader(line string) bool {
	return strings.HasPrefix(line, "##") || strings.HasPrefix(line, "```") || strings.HasPrefix(line, "~~~")
}

// Only the card header is structured. Body sections are free Markdown.
var fieldLine = regexp.MustCompile(`^-\s*((?i:task copies)|任务副本|[A-Za-z]+|当前状态|下一步|类型|负责人|父任务|主领域|关联领域|仓库)\s*[:：](.*)$`)
var labels = map[string]string{"任务副本": "task copies", "当前状态": "status", "下一步": "next", "类型": "kind", "负责人": "owner", "父任务": "parent", "主领域": "domain", "关联领域": "related", "仓库": "repos"}
var fields = []string{"status", "next", "kind", "owner", "parent", "domain", "related", "repos", "task copies"}

func field(line string) (string, string) {
	m := fieldLine.FindStringSubmatch(strings.TrimSpace(line))
	if m == nil {
		return "", ""
	}
	key := strings.ToLower(m[1])
	if v, ok := labels[key]; ok {
		key = v
	}
	if !slices.Contains(fields, key) {
		return "", ""
	}
	return key, m[2]
}
func splitNames(v string) []string {
	if v == "" {
		return nil
	}
	items := strings.Split(v, ",")
	for i := range items {
		items[i] = strings.TrimSpace(items[i])
	}
	return items
}
func parse(r io.Reader) (Task, error) {
	var t Task
	header := map[string]string{}
	const limit = 64 << 10
	scan := bufio.NewScanner(io.LimitReader(r, limit+1))
	scan.Buffer(make([]byte, 4096), limit+2)
	size := 0
	for scan.Scan() {
		size += len(scan.Bytes()) + 1
		if size > limit {
			return t, fmt.Errorf("card header exceeds 64 KiB")
		}
		line := strings.TrimSpace(strings.TrimPrefix(scan.Text(), "\uFEFF"))
		if !utf8.ValidString(line) {
			return t, fmt.Errorf("invalid UTF-8")
		}
		if endOfHeader(line) {
			break
		}
		if t.Title == "" && strings.HasPrefix(line, "# ") {
			t.Title = brief(line[2:])
		}
		key, v := field(line)
		if key == "" {
			continue
		}
		if _, ok := header[key]; ok {
			return t, fmt.Errorf("duplicate field %s", key)
		}
		header[key] = strings.TrimSpace(v)
	}
	if err := scan.Err(); err != nil {
		return t, err
	}
	t.Status = standard[header["status"]]
	t.Kind = header["kind"]
	t.Owner = brief(header["owner"])
	t.Next = brief(header["next"])
	t.ParentID = header["parent"]
	t.Domain = header["domain"]
	t.Related = splitNames(header["related"])
	t.Repos = splitNames(header["repos"])
	t.TaskCopies = splitNames(header["task copies"])
	for _, name := range t.TaskCopies {
		if !slices.Contains(t.Repos, name) {
			return t, fmt.Errorf("task copy %q must be declared in Repos", name)
		}
	}
	if t.Title == "" || t.Status == "" || !valid(t.Kind) {
		return t, i18n.Errorf("expected title, status and kind", "任务卡需要标题、有效状态和类型")
	}
	for _, key := range []string{t.Domain, t.ParentID} {
		if key != "" && !valid(key) {
			return t, fmt.Errorf("invalid ID %q", key)
		}
	}
	for _, items := range [][]string{t.Related, t.Repos, t.TaskCopies} {
		seen := map[string]bool{}
		for _, key := range items {
			if !valid(key) || seen[key] {
				return t, fmt.Errorf("invalid or duplicate reference %q", key)
			}
			seen[key] = true
		}
	}
	if slices.Contains(t.Related, t.Domain) {
		return t, fmt.Errorf("duplicate primary domain")
	}
	return t, nil
}
func cardDir(id string, archive bool) (string, error) {
	if !valid(id) {
		return "", fmt.Errorf("invalid task ID %q", id)
	}
	if archive {
		return "archive/" + id, nil
	}
	return "task/" + id, nil
}
func (w *Workspace) card(id string, archive bool) (Task, string, error) {
	dir, err := cardDir(id, archive)
	if err != nil {
		return Task{}, "", err
	}
	name := dir + "/TASK.md"
	body, err := w.document(name)
	if err != nil {
		return Task{}, "", err
	}
	t, err := parse(strings.NewReader(body))
	if err != nil {
		return t, "", fmt.Errorf("%s: %w", name, err)
	}
	t.ID, t.Path, t.Archived = id, name, archive
	return t, body, nil
}
func (w *Workspace) lookup(id string) (Task, error) {
	t, _, err := w.card(id, false)
	if errors.Is(err, fs.ErrNotExist) {
		t, _, err = w.card(id, true)
	}
	return t, err
}
func (w *Workspace) references(t Task) error {
	return w.checkReferences(t, w.lookup)
}

func (w *Workspace) checkReferences(t Task, lookup func(string) (Task, error)) error {
	for _, k := range t.Repos {
		if w.Repositories[k] == "" {
			return fmt.Errorf("unknown repo %q", k)
		}
	}
	for _, k := range append([]string{t.Domain}, t.Related...) {
		if k != "" {
			if err := w.directory("domains/"+k, false); err != nil {
				return fmt.Errorf("domain %s: %w", k, err)
			}
		}
	}
	seen := map[string]bool{t.ID: true}
	for id := t.ParentID; id != ""; {
		if seen[id] {
			return fmt.Errorf("parent cycle at %s", id)
		}
		seen[id] = true
		parent, err := lookup(id)
		if err != nil {
			return fmt.Errorf("missing or invalid parent %q: %w", id, err)
		}
		id = parent.ParentID
	}
	return nil
}
func (w *Workspace) dirs(dir string) ([]string, error) {
	names, issues, _ := w.scanDirs(dir)
	return names, errors.Join(issues...)
}

// Protected entries are not errors for discovery. A destructive operation
// depending on a complete inventory must check the third result as well.
func (w *Workspace) scanDirs(dir string) ([]string, []error, bool) {
	if w.excluded(dir) {
		return nil, nil, true
	}
	if err := w.directory(dir, false); err != nil {
		if errors.Is(err, fs.ErrNotExist) {
			return nil, nil, false
		}
		return nil, []error{err}, false
	}
	entries, err := fs.ReadDir(w.root.FS(), dir)
	if err != nil {
		return nil, []error{err}, false
	}
	var names []string
	var issues []error
	protected := false
	for _, e := range entries {
		if w.excluded(e.Name()) {
			protected = true
			continue
		}
		if strings.HasPrefix(e.Name(), ".") {
			continue
		}
		if e.Type()&fs.ModeSymlink != 0 {
			issues = append(issues, fmt.Errorf("unexpected link %s", path.Join(dir, e.Name())))
			continue
		}
		if e.IsDir() {
			if !valid(e.Name()) {
				issues = append(issues, fmt.Errorf("invalid directory ID %q", e.Name()))
				continue
			}
			names = append(names, e.Name())
		}
	}
	return names, issues, protected
}

type Filter struct {
	Parent, Kind, Query, Status, Domain string
	Archived                            bool
}

type Inventory struct {
	Tasks     []Task
	Issues    []error
	Valid     int
	Protected bool
}

func (w *Workspace) Tasks(f Filter) ([]Task, error) {
	list, err := w.Inventory(f)
	if err != nil {
		return nil, err
	}
	if list.Protected {
		return nil, errExcluded
	}
	return list.Tasks, errors.Join(list.Issues...)
}
func (w *Workspace) Inventory(f Filter) (Inventory, error) {
	var list Inventory
	if f.Status != "" && !slices.Contains(States, f.Status) {
		return list, fmt.Errorf("invalid status %q", f.Status)
	}
	dir := "task"
	if f.Archived {
		dir = "archive"
	}
	ids, issues, protected := w.scanDirs(dir)
	list = Inventory{Tasks: []Task{}, Issues: issues, Protected: protected}
	// Cache parent lookups only for this inventory. Never scan all archived
	// cards just to list active work, or keep a global current task.
	parents := map[string]Task{}
	lookup := func(id string) (Task, error) {
		if t, ok := parents[id]; ok {
			return t, nil
		}
		t, err := w.lookup(id)
		if err == nil {
			parents[id] = t
		}
		return t, err
	}
	for _, id := range ids {
		t, _, err := w.card(id, f.Archived)
		if err == nil {
			err = w.checkFile(dir + "/" + id + "/AGENTS.md")
		}
		if err == nil {
			other, _ := cardDir(id, !f.Archived)
			if !w.excluded(other) {
				if e := w.directory(other, false); e == nil {
					err = fmt.Errorf("duplicate task ID %q at %s", id, other)
				} else if !errors.Is(e, fs.ErrNotExist) {
					err = e
				}
			}
		}
		if err == nil {
			if e := w.checkReferences(t, lookup); e != nil {
				err = fmt.Errorf("%s: %w", t.Path, e)
			}
		}
		if errors.Is(err, errExcluded) {
			list.Protected = true
			continue
		}
		if err != nil {
			list.Issues = append(list.Issues, err)
			continue
		}
		list.Valid++
		if f.Status != "" && f.Status != t.Status || f.Kind != "" && t.Kind != f.Kind || f.Parent != "" && t.ParentID != f.Parent || f.Domain != "" && t.Domain != f.Domain && !slices.Contains(t.Related, f.Domain) {
			continue
		}
		if strings.Contains(strings.ToLower(id+" "+t.Title), strings.ToLower(f.Query)) {
			list.Tasks = append(list.Tasks, t)
		}
	}
	return list, nil
}

// A move never changes status or traverses the task's parent/child graph.
func (w *Workspace) Move(id string, restore bool) (Task, error) {
	unlock, err := w.lock()
	if err != nil {
		return Task{}, err
	}
	defer unlock()
	t, _, err := w.card(id, restore)
	if err != nil {
		return t, err
	}
	if len(t.TaskCopies) > 0 {
		return t, fmt.Errorf("release required Task Copies before moving %s", id)
	}
	from := path.Dir(t.Path)
	dest, _ := cardDir(id, !restore)
	if err = w.checkFile(from + "/AGENTS.md"); err != nil {
		return t, err
	}
	if err = w.movable(from, dest); err != nil {
		return t, err
	}
	if err = w.directory(path.Dir(dest), true); err != nil {
		return t, err
	}
	if _, err = w.root.Lstat(dest); !errors.Is(err, fs.ErrNotExist) {
		return t, fmt.Errorf("destination occupied: %s", dest)
	}
	if err = w.root.Rename(from, dest); err != nil {
		return t, err
	}
	t.Path, t.Archived = dest+"/TASK.md", !restore
	return t, nil
}
