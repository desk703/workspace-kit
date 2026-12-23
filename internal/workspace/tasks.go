package workspace

import (
	"bufio"
	"errors"
	"fmt"
	"io"
	"io/fs"
	"os"
	"path"
	"path/filepath"
	"regexp"
	"slices"
	"strings"
	"unicode"
	"unicode/utf8"

	"github.com/desk703/workspace-kit/internal/i18n"
)

var States = []string{"active", "blocked", "review", "planned", "done", "unknown"}
var standard = map[string]string{
	"active": "active", "blocked": "blocked", "review": "review", "planned": "planned", "done": "done",
	"进行中": "active", "受阻": "blocked", "待评审": "review", "计划中": "planned", "已完成": "done",
}

type Task struct {
	ID       string `json:"id"`
	ParentID string `json:"parentId,omitempty"`
	Kind     string `json:"kind,omitempty"`
	Owner    string `json:"owner,omitempty"`
	Path     string `json:"path"`
	Title    string `json:"title"`
	Status   string `json:"status"`
	Next     string `json:"next,omitempty"`
}
type Report struct {
	ParentID      string         `json:"parentId,omitempty"`
	Warnings      []string       `json:"warnings,omitempty"`
	SchemaVersion int            `json:"schemaVersion"`
	Workspace     string         `json:"workspace"`
	TasksDir      string         `json:"tasksDir"`
	Guide         string         `json:"guide,omitempty"`
	Counts        map[string]int `json:"counts"`
	Tasks         []Task         `json:"tasks"`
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

// Older cards use bold labels, ideographic spaces and Chinese full stops.
var fieldLine = regexp.MustCompile(`(?i)^-\s+\*{0,2}(当前状态|状态|status|下一步|next|kind|owner|负责人)\*{0,2}[ \t]*[：:。　](.*)$`)

var conflictingState = regexp.MustCompile(`待评审|进行中|受阻|计划中|未完成`)

func parse(r io.Reader, aliases map[string]string) (Task, error) {
	var t Task
	var fields, kinds, owners int
	const limit = 64 << 10
	scan := bufio.NewScanner(io.LimitReader(r, limit+1))
	var consumed int
	scan.Buffer(make([]byte, 4096), limit+2)
	for scan.Scan() {
		consumed += len(scan.Bytes()) + 1
		if consumed > limit {
			return t, i18n.Errorf("card header exceeds 64 KiB", "任务卡头超过 64 KiB")
		}
		line := strings.TrimSpace(strings.TrimPrefix(scan.Text(), "\uFEFF"))
		if !utf8.ValidString(line) {
			return t, i18n.Errorf("expected UTF-8", "需要 UTF-8 编码")
		}
		if endOfHeader(line) {
			break
		}
		if strings.HasPrefix(line, "# ") && t.Title == "" {
			t.Title = brief(line[2:])
		}
		var k, v string
		if m := fieldLine.FindStringSubmatch(line); m != nil {
			k, v = m[1], m[2]
		} else if strings.HasPrefix(line, "|") {
			k, v, _ = strings.Cut(strings.Trim(line, "|"), "|")
		} else {
			continue
		}
		v = strings.TrimSpace(v)
		switch strings.ToLower(strings.TrimSpace(k)) {
		case "status", "当前状态", "状态":
			fields++
			t.Status = standard[v]
			if t.Status == "" {
				t.Status = aliases[v]
			}
			// Accept a standalone completion sentence, never a partial
			// milestone such as "已完成初步验证" or conflicting state.
			if strings.HasPrefix(v, "已完成。") && t.Status == "" && !conflictingState.MatchString(v) {
				t.Status = "done"
			}
		case "kind":
			kinds++
			t.Kind = v
		case "owner", "负责人":
			owners++
			t.Owner = v
		case "next", "下一步":
			t.Next = brief(v)
		}
	}
	// Never pick one of several conflicting metadata lines.
	if kinds != 1 {
		t.Kind = ""
	}
	if owners != 1 {
		t.Owner = ""
	}
	if fields != 1 || t.Status == "" {
		t.Status = "unknown"
	}
	if t.Status == "unknown" || t.Status == "done" {
		t.Next = ""
	}
	return t, scan.Err()
}

// Open uses exactly the specified directory. It never searches parent checkouts.
func Open(dir string) (*Workspace, error) {
	abs, err := filepath.Abs(dir)
	if err != nil {
		return nil, err
	}
	root, err := os.OpenRoot(abs)
	if err != nil {
		return nil, err
	}

	c, err := load(root)
	if err != nil {
		root.Close()
		return nil, err
	}
	return &Workspace{root: root, config: c}, nil
}

type Workspace struct {
	root *os.Root
	config
	Language i18n.Language
}

func (w *Workspace) Close() error { return w.root.Close() }

func (w *Workspace) readCard(name string) (Task, error) {
	f, err := w.root.Open(name)
	if err != nil {
		return Task{}, err
	}
	defer f.Close()
	return parse(f, w.StatusAliases)
}

// Tasks scans immediate task directories only.
func (w *Workspace) Tasks() (Report, error) {
	return w.scanTasks("", w.taskDir())
}

func (w *Workspace) Children(parent string) (Report, error) {
	dir, err := w.childDir(parent)
	if err != nil {
		return Report{}, err
	}
	return w.scanTasks(parent, dir)
}

func (w *Workspace) scanTasks(parent, dir string) (Report, error) {
	c, root := w.config, w.root
	out := Report{ParentID: parent, SchemaVersion: 1, Workspace: brief(c.Name), TasksDir: c.taskDir(), Guide: c.Guide, Counts: map[string]int{}, Tasks: []Task{}}
	for _, s := range States {
		out.Counts[s] = 0
	}
	err := w.directory(dir, false)
	if errors.Is(err, fs.ErrNotExist) {
		if parent == "" && c.TasksDir != "" {
			out.Warnings = append(out.Warnings, fmt.Sprintf(w.Language.Text("configured task directory %q does not exist", "配置的任务目录 %q 不存在"), c.TasksDir))
		}
		return out, nil
	}
	if err != nil {
		return out, err
	}
	entries, err := fs.ReadDir(root.FS(), dir)
	if err != nil {
		return out, err
	}
	for _, entry := range entries {
		if !entry.IsDir() || !w.accept(entry.Name()) {
			continue
		}
		p := path.Join(dir, entry.Name(), "TASK.md")
		fi, err := root.Lstat(p)
		if errors.Is(err, fs.ErrNotExist) || (err == nil && !fi.Mode().IsRegular()) {
			continue
		}
		var t Task
		if err == nil {
			t, err = w.readCard(p)
		}
		if err != nil {
			t = Task{Status: "unknown"}
			out.Warnings = append(out.Warnings, fmt.Sprintf("%q: %s", p, w.Language.Error(err)))
		}
		t.locate(path.Join(parent, entry.Name()), path.Dir(p))
		out.Counts[t.Status]++
		out.Tasks = append(out.Tasks, t)
	}
	slices.SortStableFunc(out.Tasks, func(a, b Task) int { return slices.Index(States, a.Status) - slices.Index(States, b.Status) })
	return out, nil
}

// Prime surfaces a small selection. Counts always describe the complete scan.
func (r Report) Prime() Report {
	items := []Task{}
	for _, t := range r.Tasks {
		if t.Status == "unknown" || t.Status == "done" || len(items) == 5 {
			break
		}
		items = append(items, t)
	}
	r.Tasks = items
	return r
}
