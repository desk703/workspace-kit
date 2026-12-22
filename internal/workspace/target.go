package workspace

import (
	"errors"
	"fmt"
	"io/fs"
	"path"
	"path/filepath"
	"strings"
)

func (t *Task) locate(id, dir string) {
	t.ID, t.Path = id, dir+"/TASK.md"
	if parent, _, child := strings.Cut(id, "/"); child {
		t.ParentID = parent
	}
}

// IDs are logical keys, never paths supplied by the caller. Only the parent
// has to exist here so creation and lookup share the same validation.
func (w *Workspace) taskPath(id string) (string, error) {
	parent, leaf, child := strings.Cut(id, "/")
	if !child {
		if !w.accept(id) {
			return "", fmt.Errorf("invalid or excluded task %q", id)
		}
		return path.Join(w.taskDir(), id), nil
	}
	if !w.accept(leaf) {
		return "", fmt.Errorf("invalid or excluded task %q", id)
	}
	dir, err := w.childDir(parent)
	if err != nil {
		return "", err
	}
	return path.Join(dir, leaf), nil
}

func (w *Workspace) childDir(parent string) (string, error) {
	if !w.accept(parent) {
		return "", fmt.Errorf("invalid or excluded parent %q", parent)
	}
	dir := path.Join(w.taskDir(), parent)
	if err := w.checkFile(dir + "/TASK.md"); err != nil {
		return "", fmt.Errorf("parent task %q: %w", parent, err)
	}
	return dir + "/subtask", nil
}

var errNoTask = errors.New("provide a task ID or run inside its directory")

func (w *Workspace) relativeDir(dir string) (string, error) {
	abs, err := filepath.Abs(dir)
	if err != nil {
		return "", err
	}
	root, err := filepath.EvalSymlinks(w.Root())
	if err != nil {
		return "", err
	}
	at, err := filepath.EvalSymlinks(abs)
	if err != nil {
		return "", err
	}
	rel, err := filepath.Rel(root, at)
	if err != nil || !filepath.IsLocal(rel) {
		return "", errNoTask
	}
	// Reject a logical cwd that redirects to a different task via a link.
	if logical, err := filepath.Rel(w.Root(), abs); err == nil && filepath.IsLocal(logical) && logical != rel {
		return "", errors.New("ambiguous working directory through a symlink")
	}
	// Keep direct library callers on the same side of a boundary as Discover.
	for dir := filepath.ToSlash(rel); dir != "."; dir = path.Dir(dir) {
		for _, marker := range []string{configFile, ".git"} {
			if _, err := w.root.Lstat(path.Join(dir, marker)); err == nil {
				return "", fmt.Errorf("nested workspace or Git boundary at %q; specify root and task ID", dir)
			} else if !errors.Is(err, fs.ErrNotExist) {
				return "", err
			}
		}
	}
	return filepath.ToSlash(rel), nil
}

func (w *Workspace) TaskID(dir string) (string, error) {
	rel, err := w.relativeDir(dir)
	if err != nil {
		return "", err
	}
	return w.taskAt(rel)
}

func (w *Workspace) taskAt(rel string) (string, error) {
	tail, ok := strings.CutPrefix(rel, w.taskDir()+"/")
	if !ok {
		return "", errNoTask
	}
	parts := strings.Split(tail, "/")
	id := parts[0]
	remaining := parts[1:]
	if len(remaining) > 0 && remaining[0] == "subtask" {
		if len(remaining) < 2 {
			return "", errors.New("subtask directory has no target")
		}
		id += "/" + remaining[1]
		remaining = remaining[2:]
	}
	dir, err := w.taskPath(id)
	if err != nil {
		return "", err
	}
	if err := w.checkFile(dir + "/TASK.md"); err != nil {
		return "", err
	}
	// An unexpected card or a second subtask boundary makes implicit writes
	// unsafe. Never fall back to the last valid ancestor.
	for _, part := range remaining {
		dir = path.Join(dir, part)
		if strings.EqualFold(part, "subtask") {
			return "", fmt.Errorf("unexpected subtask directory %q", dir)
		}
		if _, err := w.root.Lstat(dir + "/TASK.md"); err == nil {
			return "", fmt.Errorf("unexpected nested card in %q", dir)
		} else if !errors.Is(err, fs.ErrNotExist) {
			return "", err
		}
	}
	return id, nil
}
