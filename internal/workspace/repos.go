package workspace

import (
	"errors"
	"fmt"
	"io/fs"
	"maps"
	"os"
	"os/exec"
	"path/filepath"
	"slices"
	"strings"

	"github.com/desk703/workspace-kit/internal/i18n"
)

type Repository struct {
	TaskCopy   bool   `json:"taskCopy,omitempty"`
	Name       string `json:"name"`
	ID         string `json:"id,omitempty"`
	Declared   string `json:"declared"`
	Path       string `json:"path"`
	Mapped     bool   `json:"mapped"`
	Branch     string `json:"branch,omitempty"`
	Commit     string `json:"commit,omitempty"`
	Upstream   string `json:"upstream,omitempty"`
	Difference string `json:"difference,omitempty"`
	State      string `json:"state,omitempty"`
	Warning    string `json:"warning,omitempty"`
}

func (w *Workspace) Repos(name string, status bool) ([]Repository, error) {
	return w.Checkouts(name, "", status)
}
func (w *Workspace) Checkouts(name, task string, status bool) ([]Repository, error) {
	var t Task
	if task != "" {
		var err error
		t, _, err = w.card(task, false)
		if err != nil {
			return nil, err
		}
	}
	return w.resolve(name, t, status)
}

// A task view and its checkout decisions must use the very same card revision.
func (w *Workspace) resolve(name string, t Task, status bool) ([]Repository, error) {
	if name != "" && w.Repositories[name] == "" {
		return nil, fmt.Errorf("unknown repository %q", name)
	}
	keys := slices.Sorted(maps.Keys(w.Repositories))
	if t.ID != "" {
		keys = slices.Clone(t.Repos)
		slices.Sort(keys)
		if name != "" && !slices.Contains(keys, name) {
			return nil, fmt.Errorf("repo %q is not associated with %s", name, t.ID)
		}
	}
	var layoutErr error
	if t.ID != "" {
		layoutErr = w.copyLayout(t, true)
	}
	out := []Repository{}
	for _, key := range keys {
		if name != "" && key != name {
			continue
		}
		if w.Repositories[key] == "" {
			return nil, fmt.Errorf("unknown repository %q", key)
		}
		r := Repository{Name: key, ID: w.Repositories[key], Declared: "repos/" + key, State: "unverified"}
		if err := w.locate(&r, t, layoutErr); err != nil {
			if w.excluded(r.Declared) {
				r.Declared = ""
			}
			r.Path = ""
			r.State = "unavailable"
			r.Warning = w.Language.Error(err)
		} else if status {
			r.inspectGit(w)
		}
		out = append(out, r)
	}
	return out, nil
}

// Validation covers visible paths. Resolution must also rule out hidden
// alternatives before it can select a checkout.
func (w *Workspace) copyLayout(t Task, requireComplete bool) error {
	base := "task/" + t.ID + "/"
	if requireComplete || !w.excluded(base+"repo") {
		if err := w.directory(base+"repo", false); err == nil {
			return i18n.Errorf("ambiguous checkout: unexpected repo/ directory", "存在非标准 repo/ 目录，无法确定工作副本")
		} else if !errors.Is(err, fs.ErrNotExist) {
			return err
		}
	}
	dir := base + "repos"
	if err := w.directory(dir, false); err != nil {
		if errors.Is(err, fs.ErrNotExist) || (!requireComplete && errors.Is(err, errExcluded)) {
			return nil
		}
		return err
	}
	entries, err := fs.ReadDir(w.root.FS(), dir)
	if err != nil {
		return err
	}
	for _, entry := range entries {
		name := entry.Name()
		if w.excluded(name) {
			if requireComplete {
				return errExcluded
			}
			continue
		}
		if !entry.IsDir() || !slices.Contains(t.TaskCopies, name) {
			return i18n.Errorf("unexpected checkout entry at %s. Check Task Copies", "工作副本目录中存在未确认的条目 %s，请核对任务副本字段", dir+"/"+name)
		}
	}
	return nil
}

func (w *Workspace) locate(r *Repository, t Task, layoutErr error) error {
	r.TaskCopy = slices.Contains(t.TaskCopies, r.Name)
	if t.ID != "" {
		candidate := "task/" + t.ID + "/" + r.Declared
		if r.TaskCopy {
			r.Declared = candidate
		}
		if layoutErr != nil {
			return layoutErr
		}
		if w.excluded(candidate) {
			return errExcluded
		}
		if r.TaskCopy {
			if err := w.directory(candidate, false); err != nil {
				if errors.Is(err, fs.ErrNotExist) {
					return i18n.Errorf("required task copy missing: %s", "缺少任务副本 %s", candidate)
				}
				return err
			}
		}
	}
	if w.excluded(r.Declared) {
		return errExcluded
	}
	target := r.Declared
	if mapped := w.local.Repositories[r.Name]; mapped != "" && !r.TaskCopy {
		target = mapped
		r.Mapped = true
	}
	r.Path = w.linkRoot(target)
	rel, err := filepath.Rel(w.Root(), r.Path)
	if err != nil {
		return err
	}
	if r.Mapped && (rel == "." || strings.HasPrefix(filepath.ToSlash(rel)+"/", "task/") || strings.HasPrefix(filepath.ToSlash(rel)+"/", "archive/")) {
		return errors.New("shared repository mapping cannot target workspace root, tasks or archive")
	}
	err = w.locationAllowed(filepath.Join(r.Path, ".git"))
	if errors.Is(err, fs.ErrNotExist) {
		if r.TaskCopy {
			return i18n.Errorf("required task copy lacks .git: %s", "任务副本缺少 .git %s", r.Declared)
		}
		return nil
	}
	return err
}

func (r *Repository) git(args ...string) (string, error) {
	cmd := r.gitCommand(args...)
	out, err := cmd.Output()
	return strings.TrimSpace(string(out)), err
}

func (r *Repository) gitCommand(args ...string) *exec.Cmd {
	flags := []string{"--no-optional-locks", "-c", "core.fsmonitor=false", "-C", r.Path}
	cmd := exec.Command("git", append(flags, args...)...)
	// Ignore inherited caller-repository context (e.g. from Git hooks).
	for _, env := range os.Environ() {
		if !strings.HasPrefix(strings.ToUpper(env), "GIT_") {
			cmd.Env = append(cmd.Env, env)
		}
	}
	cmd.Env = append(cmd.Env, "GIT_NO_LAZY_FETCH=1", "GIT_TERMINAL_PROMPT=0")
	return cmd
}

// A copied .git file can give Git a valid branch and index from a different
// worktree. Validate the reverse registration before running Git.
func (w *Workspace) linkedWorktree(marker string, info fs.FileInfo) bool {
	read := func(file string) (string, error) {
		root, err := os.OpenRoot(filepath.Dir(file))
		if err != nil {
			return "", err
		}
		defer root.Close()
		b, err := readSmall(root, filepath.Base(file))
		return strings.TrimSpace(string(b)), err
	}
	resolve := func(dir, p string) string {
		if filepath.IsAbs(p) {
			return filepath.Clean(p)
		}
		return filepath.Join(dir, p)
	}
	line, err := read(marker)
	target, ok := strings.CutPrefix(line, "gitdir: ")
	if err != nil || !ok || !validLocation(target) {
		return false
	}
	dir := resolve(filepath.Dir(marker), target)
	reverse := filepath.Join(dir, "gitdir")
	if w.locationAllowed(reverse) != nil {
		return false
	}
	p, err := read(reverse)
	if err != nil || !validLocation(p) {
		return false
	}
	back := resolve(dir, p)
	if w.locationAllowed(back) != nil {
		return false
	}
	st, err := os.Lstat(back)
	return err == nil && os.SameFile(info, st)
}

func (r *Repository) inspectGit(w *Workspace) {
	lang := w.Language
	r.State = "unavailable"
	marker := filepath.Join(r.Path, ".git")
	info, err := os.Lstat(marker)
	if err != nil {
		r.Warning = lang.Text("missing checkout or .git", "缺少检出目录或 .git")
		return
	}
	if !info.IsDir() && !w.linkedWorktree(marker, info) {
		r.Warning = lang.Text("worktree registration does not point back to this checkout", "工作树登记未指向当前副本")
		return
	}
	top, err := r.git("rev-parse", "--show-toplevel")
	if err != nil {
		r.Warning = lang.Text("cannot read checkout", "无法读取检出目录")
		return
	}
	a, errA := os.Stat(top)
	b, errB := os.Stat(r.Path)
	if errA != nil || errB != nil || !os.SameFile(a, b) {
		r.Warning = lang.Text("unexpected Git root", "Git 根目录与声明不一致")
		return
	}
	if strings.Contains(r.ID, "/") {
		origin, err := r.git("remote", "get-url", "origin")
		origin = strings.TrimSuffix(strings.TrimSuffix(origin, "/"), ".git")
		if err != nil || !(strings.HasSuffix(origin, "/"+r.ID) || strings.HasSuffix(origin, ":"+r.ID)) {
			r.Warning = lang.Text("origin missing or different from declared identity", "缺少 origin 或与声明的仓库不一致")
			return
		}
	}
	out, err := r.git("status", "--porcelain=v2", "--branch", "--untracked-files=normal", "--ignore-submodules=all")
	if err != nil {
		r.Warning = lang.Text("git status failed", "git status 执行失败")
		return
	}
	r.State = "clean"
	for line := range strings.Lines(out) {
		line = strings.TrimSuffix(line, "\n")
		if key, value, ok := strings.Cut(strings.TrimPrefix(line, "# branch."), " "); ok && strings.HasPrefix(line, "# branch.") {
			switch key {
			case "head":
				r.Branch = value
			case "oid":
				r.Commit = value
			case "upstream":
				r.Upstream = value
			case "ab":
				r.Difference = value
			}
		} else if !strings.HasPrefix(line, "# ") {
			r.State = "modified"
		}
	}
}

func (w *Workspace) Register(key, id string, remove bool) error {
	unlock, err := w.lock()
	if err != nil {
		return err
	}
	defer unlock()
	c := w.config
	c.Repositories = maps.Clone(c.Repositories)
	if c.Repositories == nil {
		c.Repositories = map[string]string{}
	}
	if !remove {
		if c.Repositories[key] != "" {
			return fmt.Errorf("repo %q already exists", key)
		}
		c.Repositories[key] = id
	} else {
		if c.Repositories[key] == "" {
			return fmt.Errorf("unknown repo %q", key)
		}
		if err := w.requireUnusedRepo(key); err != nil {
			return err
		}
		delete(c.Repositories, key)
	}
	return w.save(c)
}

// Run under the workspace write lock. Unlike discovery, removal needs a
// complete inventory, including custom templates that override built-ins.
func (w *Workspace) requireUnusedRepo(key string) error {
	used := func(file string) error {
		return i18n.Errorf("repository %q is used in %s. Remove that reference first", "仓库 %q 仍被 %s 引用，请先解除该引用", key, file)
	}
	if w.local.Repositories[key] != "" {
		return used(localFile)
	}
	for _, archived := range []bool{false, true} {
		tasks, err := w.Tasks(Filter{Archived: archived})
		if err != nil {
			return i18n.Errorf("cannot verify task references before removal: %w", "无法完整核对任务引用，已停止撤销登记。%w", err)
		}
		for _, t := range tasks {
			if slices.Contains(t.Repos, key) {
				return used(t.Path)
			}
		}
	}
	kinds, issues, protected := w.scanDirs("templates/task")
	if protected {
		return i18n.Errorf("cannot verify all templates before removal: %w", "无法完整核对模板引用，已停止撤销登记。%w", errExcluded)
	}
	if err := errors.Join(issues...); err != nil {
		return err
	}
	for _, kind := range kinds {
		source := "templates/task/" + kind
		t, err := w.Template(kind)
		if errors.Is(err, errExcluded) {
			return errExcluded
		}
		if err != nil {
			return i18n.Errorf("check %s/TASK.md and its template before removal: %w", "请先核对 %s/TASK.md 及其模板。%w", source, err)
		}
		if t.Source != source {
			return fmt.Errorf("template changed during removal: %s", source)
		}
		if slices.Contains(t.repositories, key) {
			return used(source + "/TASK.md")
		}
	}
	return nil
}
