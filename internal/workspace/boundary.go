package workspace

import (
	"errors"
	"io/fs"
	"os"
	"path"
	"path/filepath"
	"strings"

	"github.com/desk703/workspace-kit/internal/i18n"
)

var errExcluded = i18n.Errorf("path excluded by workspace policy", "路径受工作区排除规则保护")

// Component globs apply at every depth. No negation or local override.
func validatePatterns(patterns []string) error {
	for _, p := range patterns {
		if _, err := path.Match(p, ""); err != nil || strings.TrimSpace(p) == "" || strings.ContainsAny(p, "/\\") || p == "." || p == ".." {
			return errors.New("exclude requires valid name patterns without path separators")
		}
	}
	return nil
}
func (w *Workspace) excluded(name string) bool {
	for part := range strings.SplitSeq(filepath.ToSlash(name), "/") {
		if part == "" || part == "." || part == ".." {
			continue
		}
		for _, patterns := range [][]string{w.Exclude, w.local.Exclude} {
			for _, pattern := range patterns {
				if ok, _ := path.Match(pattern, part); ok {
					return true
				}
			}
		}
	}
	return false
}

// External mappings may live outside the workspace. Check from the common
// ancestor down, refusing links before traversing any of their children.
func (w *Workspace) locationAllowed(abs string) error {
	rel, err := filepath.Rel(w.Root(), abs)
	if err != nil {
		return err
	}
	if w.excluded(rel) {
		return errExcluded
	}
	at := w.Root()
	for part := range strings.SplitSeq(filepath.ToSlash(rel), "/") {
		at = filepath.Join(at, part)
		if part == ".." || part == "." {
			continue
		}
		st, e := os.Lstat(at)
		if e != nil {
			return e
		}
		if st.Mode()&fs.ModeSymlink != 0 {
			return errors.New("mapped paths cannot contain symbolic links")
		}
	}
	return nil
}

func (w *Workspace) movable(from, to string) error {
	if w.excluded(to) || w.excluded(from) {
		return errExcluded
	}
	return w.checkMoveDir(from, from)
}

// Check a whole directory before descending. Bare and separate Git stores
// need no .git entry. Never read their contents or follow a gitdir pointer.
func (w *Workspace) checkMoveDir(base, dir string) error {
	entries, err := fs.ReadDir(w.root.FS(), dir)
	if err != nil {
		return err
	}
	var head, objects, refs, worktrees, common, gitdir bool
	for _, e := range entries {
		name := e.Name()
		if w.excluded(name) {
			return errExcluded
		}
		if e.Type()&fs.ModeSymlink != 0 || (!e.IsDir() && !e.Type().IsRegular()) {
			return errors.New("cannot safely move links or special files")
		}
		if strings.EqualFold(name, ".git") || strings.EqualFold(name, configFile) || dir == base+"/repos" || dir == base+"/repo" {
			return i18n.Errorf("relocate checkouts or nested workspaces before moving task", "移动前请先处理工作副本或嵌套工作区")
		}
		switch name {
		case "HEAD":
			head = !e.IsDir()
		case "objects":
			objects = e.IsDir()
		case "refs":
			refs = e.IsDir()
		case "worktrees":
			worktrees = e.IsDir()
		case "commondir":
			common = !e.IsDir()
		case "gitdir":
			gitdir = !e.IsDir()
		}
	}
	if head && (objects && (refs || worktrees) || common && gitdir) {
		return i18n.Errorf("possible Git administrative directory at %s. Verify and relocate dependent worktrees and Git data before moving the task", "%s 疑似 Git 管理目录。请先核对并妥善迁出关联工作树和 Git 数据，再移动任务", dir)
	}
	for _, e := range entries {
		if e.IsDir() {
			if err := w.checkMoveDir(base, dir+"/"+e.Name()); err != nil {
				return err
			}
		}
	}
	return nil
}
