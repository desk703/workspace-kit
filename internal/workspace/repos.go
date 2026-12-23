package workspace

import (
	"errors"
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

// Resolve only the requested direct checkouts. A parent registry may also
// contain overrides for child workspaces, which are intentionally ignored.
func (w *Workspace) Repos(name string, status bool) ([]Repository, error) {
	ids := map[string]string{}
	paths, err := w.repositories(ids)
	if err != nil {
		return nil, err
	}
	if name != "" && paths[name] == "" {
		return nil, i18n.Errorf("unknown repository %q", "未声明仓库 %q", name)
	}
	var overrides map[string]string
	const file = "local_repo_map.json"
	if st, err := w.root.Lstat(file); err == nil {
		if !st.Mode().IsRegular() {
			return nil, i18n.Errorf("invalid local_repo_map.json", "local_repo_map.json 格式无效")
		}
		if err := readJSON(w.root, file, &overrides); err != nil {
			return nil, err
		}
		if overrides == nil {
			return nil, i18n.Errorf("expected repo path mapping", "需要提供仓库名称到路径的映射")
		}
	} else if !errors.Is(err, fs.ErrNotExist) {
		return nil, err
	}
	result := []Repository{}
	for _, key := range slices.Sorted(maps.Keys(paths)) {
		if name != "" && name != key {
			continue
		}
		r := Repository{Name: key, ID: ids[key], Declared: paths[key], Path: paths[key]}
		if v, ok := overrides[key]; ok {
			if strings.TrimSpace(v) == "" || strings.ContainsAny(v, "\x00\r\n") {
				return nil, i18n.Errorf("invalid local mapping for %q", "%q 的本机路径映射无效", key)
			}
			r.Mapped = true
			r.Path = v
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
