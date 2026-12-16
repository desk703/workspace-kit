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
		return nil, fmt.Errorf("unknown repository %q", name)
	}
	var overrides map[string]string
	const file = "local_repo_map.json"
	if st, err := w.root.Lstat(file); err == nil {
		if !st.Mode().IsRegular() {
			return nil, errors.New("invalid local_repo_map.json")
		}
		if err := readJSON(w.root, file, &overrides); err != nil {
			return nil, err
		}
		if overrides == nil {
			return nil, errors.New("expected repo path mapping")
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
				return nil, fmt.Errorf("invalid local mapping for %q", key)
			}
			r.Mapped = true
			r.Path = v
		}
		if !filepath.IsAbs(r.Path) {
			r.Path = filepath.Join(w.Root(), filepath.FromSlash(r.Path))
		}
		r.Path = filepath.Clean(r.Path)
		if status {
			r.inspectGit()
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

func (r *Repository) inspectGit() {
	r.State = "unavailable"
	if _, err := os.Lstat(filepath.Join(r.Path, ".git")); err != nil {
		r.Warning = "missing checkout or .git"
		return
	}
	top, err := r.git("rev-parse", "--show-toplevel")
	if err != nil {
		r.Warning = "cannot read checkout"
		return
	}
	a, errA := os.Stat(top)
	b, errB := os.Stat(r.Path)
	if errA != nil || errB != nil || !os.SameFile(a, b) {
		r.Warning = "unexpected Git root"
		return
	}
	if strings.Contains(r.ID, "/") {
		origin, err := r.git("remote", "get-url", "origin")
		origin = strings.TrimSuffix(strings.TrimSuffix(origin, "/"), ".git")
		if err != nil || !(strings.HasSuffix(origin, "/"+r.ID) || strings.HasSuffix(origin, ":"+r.ID)) {
			r.Warning = "origin missing or different from declared identity"
			return
		}
	}
	out, err := r.git("status", "--porcelain=v2", "--branch", "--untracked-files=normal", "--ignore-submodules=all")
	if err != nil {
		r.Warning = "git status failed"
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
