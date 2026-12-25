package workspace

import (
	"bufio"
	"errors"
	"fmt"
	"io"
	"io/fs"
	"regexp"
	"strings"
	"unicode"
)

type Finding struct {
	Level      string `json:"level"`
	Path       string `json:"path"`
	Message    string `json:"message"`
	Code       string `json:"code"`
	Suggestion string `json:"suggestion"`
}
type Validation struct {
	OK       bool      `json:"ok"`
	Findings []Finding `json:"findings"`
}

func (w *Workspace) Check() Validation { return w.Validate(false) }
func (w *Workspace) Validate(git bool) Validation {
	v := Validation{OK: true, Findings: []Finding{}}
	l := w.Language.Text
	structure := v.reporter(w, "structure.invalid", l("Restore the required file or directory at this path.", "核对路径并恢复所需文件或目录。"))
	w.checkGuide(&v, "AGENTS.md", structure)
	structure("context", w.directory("context", false))
	for _, dir := range []string{"templates", "repos", "local"} {
		if w.excluded(dir) {
			continue
		}
		if err := w.directory(dir, false); err != nil && !errors.Is(err, fs.ErrNotExist) {
			structure(dir, err)
		}
	}
	w.checkDiscovery(&v)
	w.checkTemplates(&v)
	w.checkTasks(&v, git)
	w.checkLinks(&v)
	if git {
		w.checkRepos(&v, Task{})
		w.checkLocal(&v)
	}
	for _, f := range v.Findings {
		if f.Level == "error" {
			v.OK = false
			break
		}
	}
	return v
}

// Keep issue codes independent of localized messages.
func (v *Validation) reporter(w *Workspace, code, suggestion string) func(string, error) {
	return func(file string, err error) {
		if err != nil {
			v.Findings = append(v.Findings, Finding{"error", file, w.Language.Error(err), code, suggestion})
		}
	}
}

// Only an explicit check reads root and task guidance. Stop at the first
// non-space rune without buffering a potentially large document.
func (w *Workspace) checkGuide(v *Validation, file string, report func(string, error)) {
	if err := w.checkFile(file); err != nil {
		report(file, err)
		return
	}
	f, err := w.root.Open(file)
	if err != nil {
		report(file, err)
		return
	}
	defer f.Close()
	reader := bufio.NewReader(f)
	for {
		r, _, err := reader.ReadRune()
		if err == io.EOF {
			l := w.Language.Text
			v.Findings = append(v.Findings, Finding{"warning", file, l("Empty guide", "指引为空"), "guide.empty",
				l("Explain where to start and when to confirm permission.", "说明从哪里开始以及何时需要确认授权。")})
			return
		}
		if err != nil || !unicode.IsSpace(r) {
			report(file, err)
			return
		}
	}
}

func (w *Workspace) checkDiscovery(v *Validation) {
	items, issues := w.catalog("", nil)
	v.Findings = append(v.Findings, issues...)
	l := w.Language.Text
	for _, c := range items {
		description, name := w.guideFields(c)
		if description == "" {
			v.Findings = append(v.Findings, Finding{"warning", c.Path, l("Missing or invalid description", "简介缺失或无效"), "discovery.description", l("Add a single description: line between opening and closing --- within the first 4 KiB.", "在文件开头 4 KiB 内的两行 --- 之间写入单行 description: 简介。")})
		}
		if name != "" && name != c.ID {
			v.Findings = append(v.Findings, Finding{"warning", c.Path, l("Skill name differs from its directory ID", "技能名称与目录 ID 不一致"), "skill.name",
				l("Verify the intended name and directory ID, then update references.", "核对技能名称和目录 ID，改名后同步引用。")})
		}
	}
}

func (w *Workspace) checkTemplates(v *Validation) {
	report := v.reporter(w, "template.invalid", w.Language.Text("Check the task header, output paths and exclusions.", "核对任务卡头、模板输出路径及排除规则。"))
	ids, issues, _ := w.scanDirs("templates/task")
	for _, issue := range issues {
		report("templates/task", issue)
	}
	for _, id := range ids {
		_, err := w.Template(id)
		report("templates/task/"+id, err)
	}
}

func (w *Workspace) checkRepos(v *Validation, task Task) {
	report := v.reporter(w, "repository.unavailable", w.Language.Text("Verify the checkout, Git identity and local mapping.", "核对检出目录、Git 身份和本机映射。"))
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

var taskDirs = []string{"docs", "repos", "test", "local", "output"}

func (w *Workspace) checkTasks(v *Validation, git bool) {
	l := w.Language.Text
	report := v.reporter(w, "task.structure", l("Check task IDs, guides and directory layout.", "核对任务 ID、入口和目录结构。"))
	card := v.reporter(w, "task.card", l("Check the task header and required fields.", "核对任务卡头和必需字段。"))
	reference := v.reporter(w, "task.reference", l("Verify parent, domain and repository references against this workspace.", "核对当前工作区内的父任务、领域和仓库引用。"))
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
			w.checkGuide(v, base+"/AGENTS.md", report)
			t, body, err := w.card(id, dir == "archive")
			card(base+"/TASK.md", err)
			if err == nil {
				v.checkMaterials(w, base, body)
				err = w.references(t)
				reference(base+"/TASK.md", err)
			}
			if err == nil && dir == "task" {
				if git && len(t.Repos) > 0 {
					w.checkRepos(v, t)
				} else {
					report(base+"/repos", w.copyLayout(t, false))
				}
			}
			for _, p := range taskDirs {
				if w.excluded(base + "/" + p) {
					continue
				}
				if err := w.directory(base+"/"+p, false); err != nil && !errors.Is(err, fs.ErrNotExist) {
					report(base+"/"+p, err)
				}
			}
		}
	}
}

func (w *Workspace) checkLinks(v *Validation) {
	l := w.Language.Text
	report := v.reporter(w, "workspace.mapping", l("Match local mapping keys to registered repositories and links.", "核对本机映射键和已登记的仓库及关联工作区。"))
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
	report = v.reporter(w, "workspace.link", l("Verify the linked path and workspace ID.", "核对关联路径和工作区 ID。"))
	for _, link := range w.Linked() {
		if link.State != "verified" {
			report(link.Name, errors.New(link.State))
		}
	}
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
			v.Findings = append(v.Findings, Finding{"warning", file, w.Language.Text("Check material reference in TASK.md", "请核对任务卡中的材料引用"), "task.material", w.Language.Text("Correct the link or confirm this is a planned deliverable.", "修正链接或确认这是计划中的交付物。")})
		}
	}
}
