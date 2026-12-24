package workspace

import (
	"crypto/rand"
	"errors"
	"fmt"
	"io/fs"
	"maps"
	"path"
	"slices"
	"strings"
	"unicode/utf8"
)

type Template struct {
	Kind         string   `json:"kind"`
	Source       string   `json:"source"`
	Description  string   `json:"description,omitempty"`
	Dirs         []string `json:"directories,omitempty"`
	Files        []string `json:"files,omitempty"`
	Card         string   `json:"card,omitempty"`
	Instructions string   `json:"instructions,omitempty"`
	extra        map[string]string
}
type starter struct {
	dirs         []string
	en, zh       string
	sections, cn string
}

var starters = map[string]starter{
	"general":  {nil, "General work", "通用工作", "", ""},
	"dev":      {[]string{"docs", "repos", "test", "local"}, "Development and acceptance", "开发与验收", "Repositories, baseline and existing changes|Allowed changes and design|Checks, exclusions and delivery", "仓库、基线与已有修改|允许改动和设计|验证范围、未覆盖项与交付"},
	"debug":    {[]string{"docs", "test", "local"}, "Investigate a problem", "排障与回归", "Symptoms, impact and environment|Observed facts and hypotheses|Ruled out|Root cause, fix and regression", "现象、影响与环境版本|观测事实与假设|已排除方向|根因、修复与回归"},
	"research": {[]string{"docs", "output", "local"}, "Research a question", "调研与判断", "Questions and assumptions|Sources, evidence and counterexamples|Findings, limits and reuse", "研究问题与假设|来源、证据与反例|判断、适用边界与反哺"},
}

func (w *Workspace) Templates() ([]Template, error) {
	kinds := map[string]Template{}
	for k, b := range starters {
		if w.excluded("templates/task/" + k) {
			continue
		}
		kinds[k] = Template{Kind: k, Source: "builtin", Description: w.Language.Text(b.en, b.zh)}
	}
	dirs, err := w.dirs("templates/task")
	if err != nil {
		return nil, err
	}
	for _, k := range dirs {
		kinds[k] = Template{Kind: k, Source: "templates/task/" + k}
	}
	out := []Template{}
	for _, key := range slices.Sorted(maps.Keys(kinds)) {
		out = append(out, kinds[key])
	}
	return out, nil
}

func (w *Workspace) Template(kind string) (Template, error) {
	if !valid(kind) {
		return Template{}, fmt.Errorf("invalid template ID %q", kind)
	}
	l := w.Language
	t := Template{Kind: kind, Source: "builtin", Instructions: l.Text(
		"# Task\n\nRun wk from this task. Read TASK.md for goal, authorization, current work and next step. Follow workspace guidance and open only relevant sources. Ask before expanding scope or creating another task, including a child. Keep questions, discussions and reviews read-only. When authorized to proceed, record decisions, evidence and next step on this card.\n\ndocs/ for review, repos/ for isolated checkouts, test/ for verification, output/ for deliverables, local/ for private inputs and evidence. Create as needed.\n",
		"# 任务入口\n\n先在这里运行 wk，读取 TASK.md 中的目标、授权、本轮工作与下一步。遵循工作区约定，按需读取相关资料。新增任务（含子任务）或超出范围前须有人的明确授权。仅查询、讨论或审阅时不要修改任务卡。获准推进工作时再把决定、证据和下一步写回原卡。\n\ndocs/ 审阅文档，repos/ 独立工作副本，test/ 专项验证，output/ 交付成果，local/ 本机输入与证据。按需创建。\n")}
	src := "templates/task/" + kind
	if err := w.directory(src, false); err == nil {
		t.Source = src
		if err = t.read(w); err != nil {
			return t, err
		}
	} else if errors.Is(err, fs.ErrNotExist) {
		b, ok := starters[kind]
		if !ok {
			return t, fmt.Errorf("unknown kind %q. Run wk task templates", kind)
		}
		t.Dirs = b.dirs
		t.Description = l.Text(b.en, b.zh)
		t.Card = l.Text("# <task-id>\n\n- Kind: "+kind+"\n- Status: planned\n- Next:\n- Parent:\n- Domain:\n- Related:\n- Repos:\n- Task Copies:\n",
			"# <task-id>\n\n- 类型："+kind+"\n- 当前状态：计划中\n- 下一步：\n- 父任务：\n- 主领域：\n- 关联领域：\n- 仓库：\n- 任务副本：\n")
		headings := l.Text("Goal|Scope and authorization|Current work|Decisions", "目标|范围与授权|本轮工作|关键决策") + "|" + l.Text(b.sections, b.cn) + "|" + l.Text("Acceptance and evidence|Materials", "验收与证据|相关材料")
		for _, heading := range strings.Split(headings, "|") {
			if heading != "" {
				t.Card += "\n## " + heading + "\n"
			}
		}
	} else {
		return t, err
	}
	// Validate the complete layout during preview and check, before staging.
	files := map[string]bool{"AGENTS.md": true, "TASK.md": true}
	for _, f := range t.Files {
		files[f] = true
	}
	for _, dir := range t.Dirs {
		for p := dir; p != "."; p = path.Dir(p) {
			if files[p] {
				return t, fmt.Errorf("file and directory collide at %s", p)
			}
		}
	}
	if strings.TrimSpace(t.Instructions) == "" {
		return t, fmt.Errorf("empty task instructions")
	}
	var err error
	t.Card, err = edit(t.Card, Change{}, &kind)
	if err != nil {
		return t, err
	}
	parsed, err := parse(strings.NewReader(t.Card))
	if err != nil {
		return t, err
	}
	if parsed.Status != "planned" || parsed.Kind != kind {
		return t, fmt.Errorf("template %q must start planned", kind)
	}
	if err := w.references(parsed); err != nil {
		return t, err
	}
	// A direct link to an input in the starter card promises a bundled file.
	// Outputs and machine-local evidence can be produced after creation.
	for _, name := range materialPaths(t.Card) {
		if err := validatePath(name); err != nil {
			return t, err
		}
		if strings.HasPrefix(name, "docs/") || strings.HasPrefix(name, "test/") {
			if w.excluded(name) {
				return t, errExcluded
			}
			if !files[name] {
				return t, fmt.Errorf("missing template input %s", name)
			}
		}
	}
	return t, nil
}

// Only copy plain files. The template is passive data, never an initializer program.
func (t *Template) read(w *Workspace) error {
	t.extra = map[string]string{}
	total, count := 0, 0
	sub, err := fs.Sub(w.root.FS(), t.Source)
	if err != nil {
		return err
	}
	return fs.WalkDir(sub, ".", func(file string, entry fs.DirEntry, e error) error {
		if e != nil || file == "." {
			return e
		}
		if w.excluded(file) {
			return errExcluded
		}
		count++
		if count > 512 || strings.HasPrefix(path.Base(file), ".") || validatePath(file) != nil || path.Base(file) == configFile || path.Base(file) == localFile || entry.Type()&fs.ModeSymlink != 0 {
			return fmt.Errorf("unsupported template entry %q", file)
		}
		if entry.IsDir() {
			t.Dirs = append(t.Dirs, file)
			return nil
		}
		b, err := readSmall(w.root, t.Source+"/"+file)
		if err != nil {
			return err
		}
		total += len(b)
		if total > 4<<20 {
			return fmt.Errorf("template exceeds 4 MiB")
		}
		if !utf8.Valid(b) {
			return fmt.Errorf("%s: expected UTF-8", file)
		}
		switch file {
		case "TASK.md":
			t.Card = string(b)
		case "AGENTS.md":
			t.Instructions += "\n" + string(b)
		case "directories.txt":
			for _, line := range strings.Split(string(b), "\n") {
				d := strings.TrimSpace(line)
				if d == "" {
					continue
				}
				if validatePath(d) != nil || strings.HasPrefix(d, ".") || strings.Contains(d, "/.") || slices.Contains(strings.Split(d, "/"), configFile) || slices.Contains(strings.Split(d, "/"), localFile) {
					return fmt.Errorf("invalid directory %q", d)
				}
				t.Dirs = append(t.Dirs, d)
			}
		default:
			t.Files = append(t.Files, file)
			t.extra[file] = string(b)
		}
		return nil
	})
}
func (w *Workspace) NewTask(id, kind string, c Change) (Task, error) {
	dest, err := cardDir(id, false)
	if err != nil {
		return Task{}, err
	}
	unlock, err := w.lock()
	if err != nil {
		return Task{}, err
	}
	defer unlock()
	for _, dir := range []string{dest, "archive/" + id} {
		if w.excluded(dir) {
			return Task{}, errExcluded
		}
		if err = w.directory(path.Dir(dir), false); err != nil && !errors.Is(err, fs.ErrNotExist) {
			return Task{}, err
		}
		if _, err = w.root.Lstat(dir); !errors.Is(err, fs.ErrNotExist) {
			return Task{}, fmt.Errorf("task ID occupied: %s", id)
		}
	}
	t, err := w.Template(kind)
	if err != nil {
		return Task{}, err
	}
	body, err := edit(strings.ReplaceAll(t.Card, "<task-id>", id), c, &kind)
	if err != nil {
		return Task{}, err
	}
	card, err := parse(strings.NewReader(body))
	if err != nil {
		return Task{}, err
	}
	card.ID, card.Path = id, dest+"/TASK.md"
	if err = w.references(card); err != nil {
		return Task{}, err
	}
	for _, p := range append(append([]string{"TASK.md", "AGENTS.md"}, t.Files...), t.Dirs...) {
		if w.excluded(p) {
			return Task{}, errExcluded
		}
	}
	if err = w.directory("task", true); err != nil {
		return Task{}, err
	}
	tmp := "task/.wk-" + rand.Text()
	if err = w.root.Mkdir(tmp, 0700); err != nil {
		return Task{}, err
	}
	defer w.root.RemoveAll(tmp)
	for _, dir := range t.Dirs {
		if err = w.directory(tmp+"/"+dir, true); err != nil {
			return Task{}, err
		}
	}
	if !w.excluded("local") {
		if err = w.directory(tmp+"/local", false); err == nil {
			if w.excluded(".gitignore") {
				return Task{}, errExcluded
			}
			if err = createFile(w.root, tmp+"/local/.gitignore", "*\n"); err != nil {
				return Task{}, err
			}
		} else if !errors.Is(err, fs.ErrNotExist) {
			return Task{}, err
		}
	}
	if err = createFile(w.root, tmp+"/TASK.md", body); err != nil {
		return Task{}, err
	}
	if err = createFile(w.root, tmp+"/AGENTS.md", t.Instructions); err != nil {
		return Task{}, err
	}
	for _, file := range t.Files {
		if err = createFile(w.root, tmp+"/"+file, strings.ReplaceAll(t.extra[file], "<task-id>", id)); err != nil {
			return Task{}, err
		}
	}
	if err = w.root.Rename(tmp, dest); err != nil {
		return Task{}, err
	}
	return card, nil
}
