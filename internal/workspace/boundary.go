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

// Both source and destination must be visible.
// WalkDir calls this before reading each directory, including hidden directories.
func (w *Workspace) movable(from, to string) error {
	if w.excluded(to) {
		return errExcluded
	}
	return fs.WalkDir(w.root.FS(), from, func(name string, d fs.DirEntry, err error) error {
		if err != nil {
			return err
		}
		if w.excluded(name) {
			return errExcluded
		}
		if d.Type()&fs.ModeSymlink != 0 || (!d.IsDir() && !d.Type().IsRegular()) {
			return errors.New("cannot safely move links or special files")
		}
		if strings.EqualFold(d.Name(), ".git") || strings.EqualFold(d.Name(), configFile) ||
			path.Dir(name) == from+"/repos" || path.Dir(name) == from+"/repo" {
			return i18n.Errorf("relocate checkouts or nested workspaces before moving task", "移动前请先处理工作副本或嵌套工作区")
		}
		return nil
	})
}
