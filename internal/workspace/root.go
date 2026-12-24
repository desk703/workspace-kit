package workspace

import (
	"errors"
	"io/fs"
	"os"
	"path/filepath"
	"strings"

	"github.com/desk703/workspace-kit/internal/i18n"
)

// Discover stops even at a worktree .git file or a broken configuration.
// Open requires a v2 marker. Never silently adopt an unconfigured folder.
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
				return "", ErrOutside
			}
			if !errors.Is(err, fs.ErrNotExist) {
				return "", err
			}
		}
		if filepath.Dir(at) == at {
			return "", ErrOutside
		}
	}
}

func (w *Workspace) Root() string { return w.root.Name() }

// Check each component before any traversal, including custom nested paths.
func (w *Workspace) directory(dir string, create bool) error {
	if w.excluded(dir) {
		return errExcluded
	}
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
			return i18n.Errorf("%s: expected a directory, not a link or file", "%s：需要真实目录，请勿使用链接或文件", prefix)
		}
	}
	return nil
}
