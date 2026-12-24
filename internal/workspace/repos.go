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

// Task paths override the primary checkout only for explicitly associated repositories.
func (w *Workspace) Repos(name string, status bool) ([]Repository, error) {
	return w.Checkouts(name, "", status)
}
func (w *Workspace) Checkouts(name, task string, status bool) ([]Repository, error) {
	ids := w.Repositories
	if name != "" && ids[name] == "" {
		return nil, fmt.Errorf("unknown repository %q", name)
	}
	var selected Task
	if task != "" {
		t, _, err := w.card(task, false)
		if err != nil {
			return nil, err
		}
		selected = t
		if name != "" && !slices.Contains(t.Repos, name) {
			return nil, fmt.Errorf("repo %q is not associated with %s", name, task)
		}
		for _, k := range t.Repos {
			if ids[k] == "" {
				return nil, fmt.Errorf("unknown repository %q", k)
			}
		}
	}
	overrides := w.local.Repositories
	result := []Repository{}
	for _, key := range slices.Sorted(maps.Keys(ids)) {
		if name != "" && name != key || task != "" && !slices.Contains(selected.Repos, key) {
			continue
		}
		base := "repos/" + key
		r := Repository{Name: key, ID: ids[key], Declared: base, Path: base}
		if mapped := overrides[key]; mapped != "" {
			r.Path = mapped
			r.Mapped = true
		}
		if task != "" {
			dir := "task/" + task + "/repo/" + key
			if err := w.directory(dir, false); err == nil {
				r.Path = dir
				r.Mapped = false
				r.TaskCopy = true
			} else if !errors.Is(err, fs.ErrNotExist) {
				return nil, err
			}
		}
		if !filepath.IsAbs(r.Path) {
			r.Path = filepath.Join(w.Root(), filepath.FromSlash(r.Path))
		}
		r.Path = filepath.Clean(r.Path)
		if status {
			r.inspectGit(w.Language)
		}
		result = append(result, r)
	}
	return result, nil
}

func (r *Repository) git(args ...string) (string, error) {
	flags := []string{"--no-optional-locks", "-c", "core.fsmonitor=false", "-C", r.Path}
	cmd := exec.Command("git", append(flags, args...)...)
	// Ignore inherited caller-repository context (e.g. from Git hooks).
	for _, env := range os.Environ() {
		if !strings.HasPrefix(strings.ToUpper(env), "GIT_") {
			cmd.Env = append(cmd.Env, env)
		}
	}
	cmd.Env = append(cmd.Env, "GIT_NO_LAZY_FETCH=1", "GIT_TERMINAL_PROMPT=0")
	out, err := cmd.Output()
	return strings.TrimSpace(string(out)), err
}

func (r *Repository) inspectGit(lang i18n.Language) {
	r.State = "unavailable"
	if _, err := os.Lstat(filepath.Join(r.Path, ".git")); err != nil {
		r.Warning = lang.Text("missing checkout or .git", "缺少检出目录或 .git")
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
		for _, a := range []bool{false, true} {
			tasks, err := w.Tasks(Filter{Archived: a})
			if err != nil {
				return err
			}
			for _, t := range tasks {
				if slices.Contains(t.Repos, key) {
					return fmt.Errorf("repo used by %s", t.ID)
				}
			}
		}
		if w.local.Repositories[key] != "" {
			return fmt.Errorf("remove local mapping for %q first", key)
		}
		delete(c.Repositories, key)
	}
	return w.save(c)
}
