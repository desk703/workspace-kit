package workspace

import (
	"errors"
	"fmt"
	"io/fs"
	"os"
	"path/filepath"
	"strings"
)

// Discover stops even at a worktree .git file or a broken configuration.
// An unconfigured directory still behaves as a standalone workspace.
func Discover(dir string) (string, error) {
	start, err := filepath.Abs(dir)
	if err != nil {
		return "", err
	}
	start, err = filepath.EvalSymlinks(start)
	if err != nil {
		return "", err
	}
	for at := start; ; at = filepath.Dir(at) {
		for _, marker := range []string{configFile, ".git"} {
			_, err := os.Lstat(filepath.Join(at, marker))
			if err == nil {
				if marker == configFile {
					return at, nil
				}
				return start, nil
			}
			if !errors.Is(err, fs.ErrNotExist) {
				return "", err
			}
		}
		if filepath.Dir(at) == at {
			return start, nil
		}
	}
}

func (w *Workspace) Root() string { return w.root.Name() }

func (w *Workspace) TaskID(dir string) (string, error) {
	abs, err := filepath.Abs(dir)
	if err != nil {
		return "", err
	}
	at, err := filepath.EvalSymlinks(abs)
	if err != nil {
		return "", err
	}
	rel, err := filepath.Rel(w.Root(), at)
	if err == nil {
		if tail, ok := strings.CutPrefix(filepath.ToSlash(rel), w.taskDir()+"/"); ok {
			id, _, _ := strings.Cut(tail, "/")
			if w.accept(id) {
				return id, nil
			}
		}
	}
	return "", errors.New("provide a task ID or run inside its directory")
}

func (w *Workspace) accept(id string) bool {
	return id != "" && !strings.HasPrefix(id, ".") && !strings.ContainsAny(id, "/\\:") && filepath.IsLocal(id) && !w.excluded(id)
}

// Check each component before any traversal, including custom nested paths.
func (w *Workspace) directory(dir string, create bool) error {
	var prefix string
	for _, part := range strings.Split(dir, "/") {
		if prefix != "" {
			prefix += "/"
		}
		prefix += part
		st, err := w.root.Lstat(prefix)
		if create && errors.Is(err, fs.ErrNotExist) {
			if err = w.root.Mkdir(prefix, 0755); err != nil && !errors.Is(err, fs.ErrExist) {
				return err
			}
			st, err = w.root.Lstat(prefix)
		}
		if err != nil {
			return err
		}
		if !st.IsDir() {
			return fmt.Errorf("%s: expected a directory, not a link or file", prefix)
		}
	}
	return nil
}

func (w *Workspace) ConfigSource() string {
	if _, err := w.root.Lstat(configFile); err == nil {
		return configFile
	}
	return "defaults"
}

func (w *Workspace) Routes() []string {
	routes := []string{}
	if w.directory(w.SkillsDir, false) != nil {
		return routes
	}
	for _, file := range []string{"AGENTS.md", "SKILLS.md"} {
		file = w.SkillsDir + "/" + file
		if st, err := w.root.Lstat(file); err == nil && st.Mode().IsRegular() {
			routes = append(routes, file)
		}
	}
	return routes
}
