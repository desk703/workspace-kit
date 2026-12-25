package workspace

import (
	"errors"
	"fmt"
	"io/fs"
	"path"
	"path/filepath"
	"regexp"
	"slices"
	"strings"
)

// View deliberately has no workspace-wide task list. Even malformed sibling
// cards should have no effect on opening a task.
type View struct {
	*Summary
	Scope    string   `json:"scope"`
	Location string   `json:"location"`
	Rules    []string `json:"rules"`
	Task     *Task    `json:"task,omitempty"`
	Revision string   `json:"revision,omitempty"`

	Capabilities     []Capability `json:"capabilities,omitempty"`
	MoreCapabilities bool         `json:"moreCapabilities,omitempty"`
	Entries          []string     `json:"entries"`
	Repos            []Repository `json:"repositories,omitempty"`
	Commands         []string     `json:"commands"`
	Warnings         []string     `json:"warnings,omitempty"`
}

func (w *Workspace) Location(dir string) (string, error) {
	real, err := filepath.EvalSymlinks(dir)
	if err != nil {
		return "", err
	}
	loc, err := filepath.Rel(w.Root(), real)
	if err != nil || !filepath.IsLocal(loc) {
		return "", ErrOutside
	}
	if w.excluded(loc) {
		return "", errExcluded
	}
	return filepath.ToSlash(loc), nil
}

func TaskAt(loc string) string {
	parts := strings.Split(loc, "/")
	if len(parts) > 1 && parts[0] == "task" && valid(parts[1]) {
		return parts[1]
	}
	return ""
}

func (w *Workspace) View(loc string) (View, error) {
	v := View{Scope: "workspace", Location: loc, Entries: []string{}, Rules: []string{}, Commands: []string{"wk task list", "wk task templates", "wk repo list", "wk workspace list", "wk check", "wk check list"}}
	if w.excluded(loc) {
		return v, errExcluded
	}
	if loc != "." && validatePath(loc) != nil {
		return v, ErrOutside
	}
	add := func(file string, required bool) {
		if err := w.checkFile(file); err == nil {
			v.Rules = append(v.Rules, file)
		} else if required || !errors.Is(err, fs.ErrNotExist) {
			v.Warnings = append(v.Warnings, err.Error())
		}
	}
	add("AGENTS.md", true)
	parts := strings.Split(loc, "/")
	if loc != "." {
		p := ""
		for i, part := range parts {
			p = path.Join(p, part)
			add(p+"/AGENTS.md", i == 1 && parts[0] == "task")
		}
	}
	entry := func(dir string, required bool) {
		if w.excluded(dir) {
			return
		}
		if err := w.directory(dir, false); err == nil {
			name := dir + "/AGENTS.md"
			if w.checkFile(name) == nil && !slices.Contains(v.Rules, name) {
				v.Entries = append(v.Entries, name)
			} else {
				v.Entries = append(v.Entries, dir+"/")
			}
		} else if required || !errors.Is(err, fs.ErrNotExist) {
			v.Warnings = append(v.Warnings, err.Error())
		}
	}
	for _, p := range []string{"context", "skills", "tools", "templates/task"} {
		entry(p, p == "context")
	}
	var domainID string
	switch parts[0] {
	case "archive":
		v.Scope = "archive"
		v.Commands = []string{"wk task list --archived", "wk task restore --help"}
	case "task":
		v.Scope = "tasks"
		if len(parts) == 1 {
			break
		}
		id := TaskAt(loc)
		d, err := w.Detail(id, false, false)
		if err != nil {
			return v, err
		}
		v.Scope = "task"
		v.Task = &d.Task
		v.Revision = d.Revision
		v.Summary = d.Summary
		v.Warnings = append(v.Warnings, d.Warnings...)
		v.Commands = []string{"wk task show", "wk task show --handoff", "wk task update --help", "wk check", "wk check list"}
		for _, domain := range append([]string{d.Task.Domain}, d.Task.Related...) {
			if domain != "" {
				entry("domains/"+domain, true)
			}
		}
		for _, part := range []string{"docs", "test", "output", "local", "repos"} {
			entry("task/"+id+"/"+part, false)
		}
		if len(d.Task.Repos) > 0 {
			v.Repos, err = w.resolve("", d.Task, false)
			if err != nil {
				return v, err
			}
			v.Commands = append(v.Commands, "wk repo status --task "+id)
		}
	case "domains":
		v.Scope = "domains"
		if len(parts) > 1 {
			v.Scope = "domain"
			domainID = parts[1]
			entry("domains/"+parts[1], true)
			v.Commands[0] = "wk task list --domain " + parts[1]
		}
	case "skills", "tools", "context", "templates", "repos":
		v.Scope = parts[0]
	}
	if v.Scope == "workspace" || v.Scope == "domains" {
		names, err := w.dirs("domains")
		if err != nil {
			return v, err
		}
		for i, name := range names {
			if i == 12 {
				v.Entries = append(v.Entries, "domains/")
				break
			}
			entry("domains/"+name, true)
		}
	}
	if v.Scope == "workspace" || v.Scope == "domain" || v.Scope == "task" {
		w.preview(&v, domainID)
	}
	return v, nil
}

type Finding struct {
	Level   string `json:"level"`
	Path    string `json:"path"`
	Message string `json:"message"`
}
type Validation struct {
	OK       bool      `json:"ok"`
	Findings []Finding `json:"findings"`
}

func (w *Workspace) Check() Validation { return w.Validate(false) }
func (w *Workspace) Validate(git bool) Validation {
	v := Validation{OK: true, Findings: []Finding{}}
	report := func(file string, err error) {
		if err != nil {
			v.OK = false
			v.Findings = append(v.Findings, Finding{"error", file, w.Language.Error(err)})
		}
	}
	report("AGENTS.md", w.checkFile("AGENTS.md"))
	_, issues := w.catalog("", nil)
	if len(issues) > 0 {
		v.OK = false
		v.Findings = append(v.Findings, issues...)
	}
	report("context", w.directory("context", false))
	for _, dir := range []string{"templates", "repos"} {
		if w.excluded(dir) {
			continue
		}
		if err := w.directory(dir, false); err != nil && !errors.Is(err, fs.ErrNotExist) {
			report(dir, err)
		}
	}
	list, err := w.Templates()
	report("templates/task", err)
	for _, t := range list {
		if t.Source != "builtin" {
			_, err := w.Template(t.Kind)
			report(t.Source, err)
		}
	}
	verify := func(task Task) {
		repos, err := w.resolve("", task, true)
		report(task.Path, err)
		for _, r := range repos {
			if r.State == "unavailable" {
				file := r.Declared
				if file == "" {
					file = configFile
				}
				report(file, errors.New(r.Warning))
			}
		}
	}
	if git {
		verify(Task{})
	}
	seen := map[string]bool{}
	for _, dir := range []string{"task", "archive"} {
		names, issues, _ := w.scanDirs(dir)
		for _, issue := range issues {
			report(dir, issue)
		}
		for _, id := range names {
			base := dir + "/" + id
			if seen[id] {
				report(base, fmt.Errorf("duplicate task ID %q", id))
			}
			seen[id] = true
			report(base+"/AGENTS.md", w.checkFile(base+"/AGENTS.md"))
			t, body, err := w.card(id, dir == "archive")
			if err == nil {
				v.checkMaterials(w, base, body)
			}
			if err == nil {
				err = w.references(t)
			}
			report(base+"/TASK.md", err)
			if err == nil && dir == "task" {
				if git && len(t.Repos) > 0 {
					verify(t)
				} else if !w.excluded(base + "/repos") {
					report(base+"/repos", w.copyLayout(t))
				}
			}
			for _, p := range []string{"docs", "repos", "test", "local", "output"} {
				if w.excluded(base + "/" + p) {
					continue
				}
				if err := w.directory(base+"/"+p, false); err != nil && !errors.Is(err, fs.ErrNotExist) {
					report(base+"/"+p, err)
				}
			}
		}
	}
	for k := range w.local.Repositories {
		if w.Repositories[k] == "" {
			report(localFile, fmt.Errorf("unregistered repo %q", k))
		}
	}
	for k := range w.local.Links {
		if _, ok := w.Links[k]; !ok {
			report(localFile, fmt.Errorf("unregistered link %q", k))
		}
	}
	for _, link := range w.Linked() {
		if link.State != "verified" {
			report(link.Name, errors.New(link.State))
		}
	}
	return v
}

// Only diagnose literal task-local material links. External systems, URLs,
// user-defined directories and references to other tasks have their own owners.
var materialLink = regexp.MustCompile(`\]\((?:\./)?((?:docs|test|output|local)/[^#?)\s]+)(?:#[^)]*)?\)`)

func materialPaths(body string) []string {
	var paths []string
	seen := map[string]bool{}
	var blocks cardBlocks
	for line := range strings.Lines(body) {
		if blocks.classify(line) != plain || !linkCandidate(line) {
			continue
		}
		for _, match := range materialLink.FindAllStringSubmatch(line, -1) {
			name := match[1]
			if seen[name] {
				continue
			}
			seen[name] = true
			paths = append(paths, name)
		}
	}
	return paths
}

func (v *Validation) checkMaterials(w *Workspace, base, body string) {
	for _, name := range materialPaths(body) {
		if validatePath(name) != nil {
			continue
		}
		file := base + "/" + name
		if w.excluded(file) {
			continue
		}
		if err := w.checkFile(file); err != nil {
			v.Findings = append(v.Findings, Finding{"warning", file, w.Language.Text("Check material reference in TASK.md", "请核对任务卡中的材料引用")})
		}
	}
}
