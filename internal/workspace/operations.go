package workspace

import (
	"crypto/rand"
	"encoding/json"
	"errors"
	"io"
	"io/fs"
	"maps"
	"os"
	"os/exec"
	"path/filepath"
	"slices"
	"strings"

	"github.com/desk703/workspace-kit/internal/i18n"
)

// RunCheck executes one explicitly selected local check.
func (w *Workspace) RunCheck(id string, stdout, stderr io.Writer) error {
	check, ok := w.Checks[id]
	if !ok {
		return i18n.Errorf("unknown check %q", "未声明检查项 %q", id)
	}
	cmd := exec.Command(check.Command[0], check.Command[1:]...)
	cmd.Dir = w.root.Name()
	cmd.Stdout, cmd.Stderr = stdout, stderr
	return cmd.Run()
}

func createFile(root *os.Root, name, content string) error {
	f, err := root.OpenFile(name, os.O_WRONLY|os.O_CREATE|os.O_EXCL, 0644)
	if err != nil {
		return err
	}
	_, writeErr := io.WriteString(f, content)
	if err = errors.Join(writeErr, f.Close()); err != nil {
		root.Remove(name)
	}
	return err
}

func Init(dir, name string, lang i18n.Language) error { return InitID(dir, name, "", lang) }
func InitID(dir, name, id string, lang i18n.Language) (err error) {
	if id == "" {
		id = "ws-" + strings.ToLower(rand.Text())
	}
	abs, err := filepath.Abs(dir)
	if err != nil {
		return err
	}
	if name == "" {
		name = filepath.Base(abs)
	}
	c := config{SchemaVersion: 2, ID: id, Name: name}
	if err = c.validate(); err != nil {
		return err
	}
	data, err := json.MarshalIndent(c, "", "  ")
	if err != nil {
		return err
	}
	if len(data) >= 64<<10 {
		return errors.New("configuration too large")
	}
	root, err := os.OpenRoot(abs)
	if err != nil {
		return err
	}
	defer root.Close()
	if _, err := root.Lstat(configFile); !errors.Is(err, os.ErrNotExist) {
		return errors.New("workspace-kit.json already exists or is inaccessible")
	}
	// Preserve existing guides and Git rules. Publish the workspace marker last.
	var created []string
	defer func() {
		if err != nil {
			for i := len(created) - 1; i >= 0; i-- {
				root.Remove(created[i])
			}
		}
	}()
	if info, e := root.Lstat("context"); errors.Is(e, os.ErrNotExist) {
		if err = root.Mkdir("context", 0755); err != nil {
			return err
		}
		created = append(created, "context")
	} else if e != nil || !info.IsDir() {
		return errors.New("context must be a directory")
	}
	// Git does not keep empty directories. Existing context can stay as-is.
	if entries, e := fs.ReadDir(root.FS(), "context"); e != nil {
		return e
	} else if len(entries) == 0 {
		if err = createFile(root, "context/.gitkeep", ""); err != nil {
			return err
		}
		created = append(created, "context/.gitkeep")
	}
	for _, item := range []struct{ name, body string }{
		{".gitignore", "/" + strings.Join(localPatterns, "\n/") + "\n"},
		{"AGENTS.md", lang.Text(
			"# Workspace\n\nRun wk first. Use wk --help for commands and wk find for domains, skills and tools. Read the relevant domain guide, then open only the SKILL.md or tool AGENTS.md needed for this task. Discovery does not authorize execution.\n\nWhen adopting or restructuring a workspace, run wk check --json before and after changes. Review findings and fix only authorized issues. Use wk check --git for Git isolation when permitted. Ask before deleting, changing tracking or handling sensitive data.\n\nUse wk task list to find work only when no task is selected. Never assume a default task. Create a task or child only on explicit human request or authorization. Stay within scope and obtain authorization before expanding it. Keep questions, discussions and reviews read-only. When authorized to proceed, record decisions, results and next steps on the original card.\n\ncontext/ shared knowledge, domains/ professional areas, skills/ methods, tools/ programs, templates/task/ starter files, repos/ checkouts, task/ work, archive/ history. Create directories only as needed. Use wk task templates to choose a starting point. Keep workspace-kit.local.json, local/ (workspace runtime data) and task/*/local/ (task material) private. Check Git ignore rules before committing.\n\nAfter initializing a workspace or creating a formal task, if network access is allowed, you may run wk update --check --json once. Mention a newer version if available. Ignore lookup failures. Upgrade only on explicit user request.\n",
			"# 工作入口\n\n先运行 wk。用 wk --help 查看命令，用 wk find 查找领域、技能和工具。先看相关领域指引，按需读取对应的 SKILL.md 或工具的 AGENTS.md。发现能力不代表获准执行。\n\n接管或调整工作区结构时，先运行 wk check --json，按诊断和授权修复，再复查。获准核对 Git 隔离时用 wk check --git。删除、改变跟踪状态或处理敏感数据前先确认。\n\n没有当前任务时才用 wk task list 查找工作，不默认选择任务。仅在人明确要求或授权建卡时才创建任务，子任务同样适用。超出范围前说明影响并取得授权。仅查询、讨论或审阅时保持只读。获准推进工作时再将决定、结果和下一步写回原卡。\n\ncontext/ 共享知识，domains/ 专业领域，skills/ 方法，tools/ 工具，templates/task/ 自定义模板，repos/ 工作副本，task/ 任务，archive/ 归档。目录按需创建。用 wk task templates 查看模板。工作区运行数据放 local/，任务私有材料放 task/<id>/local/。这些目录和 workspace-kit.local.json 不提交，提交前核对 Git 忽略规则。\n\n初始化工作区或新建正式任务后，若允许联网，可运行一次 wk update --check --json。有新版时提醒用户，查询失败不影响任务。仅在用户明确要求时升级。\n")},
		{configFile, string(data) + "\n"},
	} {
		if info, e := root.Lstat(item.name); e == nil && info.Mode().IsRegular() && item.name != configFile {
			continue
		}
		if err = createFile(root, item.name, item.body); err != nil {
			return err
		}
		created = append(created, item.name)
	}
	return nil
}
func (w *Workspace) linkRoot(v string) string {
	if filepath.IsAbs(v) {
		return filepath.Clean(v)
	}
	return filepath.Join(w.Root(), v)
}
func (w *Workspace) Link(key, target string, remove bool) error {
	if !valid(key) {
		return errors.New("invalid workspace key")
	}
	unlock, err := w.lock()
	if err != nil {
		return err
	}
	defer unlock()
	c := w.config
	c.Links = maps.Clone(c.Links)
	if c.Links == nil {
		c.Links = map[string]Link{}
	}
	if w.local.Links[key] != "" {
		return errors.New("remove local link mapping first")
	}
	_, exists := c.Links[key]
	if remove {
		if !exists {
			return errors.New("unknown workspace link")
		}
		delete(c.Links, key)
	} else {
		if exists || strings.TrimSpace(target) == "" {
			return errors.New("duplicate link or missing target")
		}
		abs := w.linkRoot(target)
		rel, err := filepath.Rel(w.Root(), abs)
		if err != nil {
			return err
		}
		id, err := w.linkID(abs)
		if err != nil {
			return err
		}
		c.Links[key] = Link{ID: id, Path: filepath.ToSlash(rel)}
	}
	return w.save(c)
}

// Read only the shared marker. Never expand a peer's links, tasks or local settings.
func (w *Workspace) linkID(abs string) (string, error) {
	if err := w.locationAllowed(filepath.Join(abs, configFile)); err != nil {
		return "", err
	}
	root, err := os.OpenRoot(abs)
	if err != nil {
		return "", err
	}
	defer root.Close()
	var c config
	if err = readJSON(root, configFile, &c); err != nil {
		return "", err
	}
	return c.ID, c.validate()
}

type LinkedWorkspace struct {
	Name     string `json:"name"`
	ID       string `json:"id"`
	Declared string `json:"declared"`
	Path     string `json:"path,omitempty"`
	Mapped   bool   `json:"mapped"`
	Located  bool   `json:"located"`
	State    string `json:"state"`
}

func (w *Workspace) Linked() []LinkedWorkspace {
	out := []LinkedWorkspace{}
	for _, key := range slices.Sorted(maps.Keys(w.Links)) {
		link := w.Links[key]
		item := LinkedWorkspace{Name: key, ID: link.ID, State: "unavailable"}
		if !w.excluded(link.Path) {
			item.Declared = link.Path
		}
		target := link.Path
		if local := w.local.Links[key]; local != "" {
			target = local
			item.Mapped = true
		}
		abs := w.linkRoot(target)
		id, err := w.linkID(abs)
		if err == nil || errors.Is(err, fs.ErrNotExist) {
			item.Path = abs
		}
		if err == nil {
			item.Located = true
			item.State = "verified"
			if id != link.ID {
				item.State = "mismatch"
			}
		}
		out = append(out, item)
	}
	return out
}
func (w *Workspace) CheckDescriptions() map[string]string {
	out := map[string]string{}
	for name, c := range w.Checks {
		out[name] = c.Description
	}
	return out
}
