package workspace

import (
	"errors"
	"path"
	"strings"
)

// Entries identifies files, never loads rules or follows references in cards.
type Entries struct {
	Config   string   `json:"config"`
	Workflow string   `json:"workflow,omitempty"`
	Guide    string   `json:"guide,omitempty"`
	Rules    []string `json:"rules,omitempty"`
	Routes   []string `json:"routes,omitempty"`
}

func (w *Workspace) entries(rel string) Entries {
	e := Entries{Config: w.ConfigSource(), Workflow: w.Workflow, Guide: w.Guide, Routes: w.Routes()}
	dir := "."
	for {
		name := path.Join(dir, "AGENTS.md")
		if st, err := w.root.Lstat(name); err == nil && st.Mode().IsRegular() {
			e.Rules = append(e.Rules, name)
		}
		if rel == "." || rel == "" {
			break
		}
		var part string
		part, rel, _ = strings.Cut(rel, "/")
		dir = path.Join(dir, part)
	}
	return e
}

type Context struct {
	Entries
	State      string `json:"state"`
	Reason     string `json:"reason,omitempty"`
	Task       *Task  `json:"task,omitempty"`
	ParentPath string `json:"parentPath,omitempty"`
	Local      string `json:"local,omitempty"`
	Resume     string `json:"resume,omitempty"`
	Revision   string `json:"revision,omitempty"`
}

// Context is independent of the five-item workspace summary. A failed
// inference never selects a task from that summary.
func (w *Workspace) Context(dir string) Context {
	rel, err := w.relativeDir(dir)
	if err != nil {
		return Context{Entries: w.entries("."), State: "unresolved", Reason: w.Language.Error(err)}
	}
	c := Context{Entries: w.entries(rel), State: "none"}
	id, err := w.taskAt(rel)
	if errors.Is(err, errNoTask) {
		return c
	}
	if err == nil {
		var d Detail
		d, err = w.Detail(id, true, false)
		if err == nil {
			c.State, c.Task, c.Revision = "resolved", &d.Task, d.Revision
			c.ParentPath, c.Local, c.Resume = d.ParentPath, d.Local, d.Resume
			return c
		}
	}
	c.State, c.Reason = "unresolved", w.Language.Error(err)
	return c
}
