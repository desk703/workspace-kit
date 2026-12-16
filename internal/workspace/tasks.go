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
	"slices"
	"strings"
	"unicode"
	"unicode/utf8"
)

var States = []string{"active", "blocked", "review", "planned", "done", "unknown"}
var standard = map[string]string{
	"active": "active", "blocked": "blocked", "review": "review", "planned": "planned", "done": "done",
	"进行中": "active", "受阻": "blocked", "待评审": "review", "计划中": "planned", "已完成": "done",
}

type Task struct {
	ID     string `json:"id"`
	Path   string `json:"path"`
	Title  string `json:"title"`
	Status string `json:"status"`
	Next   string `json:"next,omitempty"`
}
type Report struct {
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

func parse(r io.Reader, aliases map[string]string) (Task, error) {
	var t Task
	var fields int
	const limit = 64 << 10
	scan := bufio.NewScanner(io.LimitReader(r, limit+1))
	var consumed int
	scan.Buffer(make([]byte, 4096), limit+2)
	for scan.Scan() {
		consumed += len(scan.Bytes()) + 1
		if consumed > limit {
			return t, errors.New("card header exceeds 64 KiB")
		}
		line := strings.TrimSpace(strings.TrimPrefix(scan.Text(), "\uFEFF"))
		if !utf8.ValidString(line) {
			return t, errors.New("expected UTF-8")
		}
		if strings.HasPrefix(line, "##") || strings.HasPrefix(line, "```") || strings.HasPrefix(line, "~~~") {
			break
		}
		if strings.HasPrefix(line, "# ") && t.Title == "" {
			t.Title = brief(line[2:])
		}
		var k, v string
		if strings.HasPrefix(line, "- ") {
			i := strings.IndexAny(line, ":：")
			if i < 2 {
				continue
			}
			_, size := utf8.DecodeRuneInString(line[i:])
			k, v = line[2:i], line[i+size:]
		} else if strings.HasPrefix(line, "|") {
			k, v, _ = strings.Cut(strings.Trim(line, "|"), "|")
		} else {
			continue
		}
		v = strings.TrimSpace(v)
		switch strings.ToLower(strings.TrimSpace(k)) {
		case "status", "当前状态":
			fields++
			t.Status = standard[v]
			if t.Status == "" {
				t.Status = aliases[v]
			}
		case "next", "下一步":
			t.Next = brief(v)
		}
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
	return &Workspace{root, c}, nil
}

type Workspace struct {
	root *os.Root
	config
}

func (w *Workspace) Close() error { return w.root.Close() }

// Tasks scans immediate task directories only.
func (w *Workspace) Tasks() (Report, error) {
	c, root := w.config, w.root
	out := Report{SchemaVersion: 1, Workspace: brief(c.Name), TasksDir: c.TasksDir, Guide: c.Guide, Counts: map[string]int{}, Tasks: []Task{}}
	for _, s := range States {
		out.Counts[s] = 0
	}
	info, err := root.Lstat(c.TasksDir)
	if errors.Is(err, fs.ErrNotExist) {
		return out, nil
	}
	if err != nil {
		return out, err
	}
	if !info.IsDir() {
		return out, fmt.Errorf("%s: expected a directory, not a link or file", c.TasksDir)
	}
	entries, err := fs.ReadDir(root.FS(), c.TasksDir)
	if err != nil {
		return out, err
	}
	for _, entry := range entries {
		if !entry.IsDir() || strings.HasPrefix(entry.Name(), ".") {
			continue
		}
		p := path.Join(c.TasksDir, entry.Name(), "TASK.md")
		fi, err := root.Lstat(p)
		if errors.Is(err, fs.ErrNotExist) {
			continue
		}
		if err != nil {
			return out, err
		}
		if !fi.Mode().IsRegular() {
			continue
		}
		file, err := root.Open(p)
		if err != nil {
			return out, err
		}
		t, err := parse(file, c.StatusAliases)
		file.Close()
		if err != nil {
			return out, fmt.Errorf("%s: %w", p, err)
		}
		t.ID, t.Path = entry.Name(), p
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
