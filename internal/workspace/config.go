// Package workspace reads a single local workspace. Inspection never executes project code.
package workspace

import (
	"bytes"
	"crypto/rand"
	"encoding/json"
	"errors"
	"fmt"
	"io"
	"io/fs"
	"os"
	"path/filepath"
	"regexp"
	"strings"

	"github.com/desk703/workspace-kit/internal/i18n"
)

const configFile = "workspace-kit.json"

type Check struct {
	Description string   `json:"description"`
	Command     []string `json:"command"`
}

const Version = "2.0.0"
const localFile = "workspace-kit.local.json"

var ErrOutside = i18n.Errorf("outside a workspace. Use wk workspace init to start one", "当前目录不属于工作区。可用 wk workspace init 初始化")

type Link struct {
	ID   string `json:"id"`
	Path string `json:"path"`
}

type config struct {
	ID            string            `json:"id"`
	Exclude       []string          `json:"exclude,omitempty"`
	SchemaVersion int               `json:"schemaVersion"`
	Name          string            `json:"name"`
	Repositories  map[string]string `json:"repositories,omitempty"`
	Links         map[string]Link   `json:"links,omitempty"`
	Checks        map[string]Check  `json:"checks,omitempty"`
}

type machine struct {
	Links        map[string]string `json:"links"`
	Exclude      []string          `json:"exclude"`
	Repositories map[string]string `json:"repositories"`
}

type Workspace struct {
	root *os.Root
	config
	local    machine
	Language i18n.Language
}

func readSmall(root *os.Root, name string) ([]byte, error) {
	info, err := root.Lstat(name)
	if err != nil {
		return nil, err
	}
	if !info.Mode().IsRegular() {
		return nil, i18n.Errorf("%s: expected regular file", "%s：需要普通文件", name)
	}
	f, err := root.Open(name)
	if err != nil {
		return nil, err
	}
	defer f.Close()
	const limit = 64 << 10
	data, err := io.ReadAll(io.LimitReader(f, limit+1))
	if err != nil {
		return nil, err
	}
	if len(data) > limit {
		return nil, i18n.Errorf("%s: file exceeds 64 KiB", "%s：文件超过 64 KiB", name)
	}
	return data, nil
}

func readJSON(root *os.Root, name string, v any) error {
	data, err := readSmall(root, name)
	if err != nil {
		return err
	}
	dec := json.NewDecoder(bytes.NewReader(data))
	dec.DisallowUnknownFields()
	if err := dec.Decode(v); err != nil {
		return i18n.Errorf("%s: %w", "%s：%w", name, err)
	}
	if err := dec.Decode(new(any)); err != io.EOF {
		return i18n.Errorf("%s: unexpected trailing data", "%s：末尾包含多余数据", name)
	}
	return nil
}

// Use the same portable relative paths on Windows and Unix.
func validatePath(name string) error {
	if !fs.ValidPath(name) || name == "." || strings.ContainsAny(name, ":\\") || !filepath.IsLocal(name) {
		return i18n.Errorf("expected a workspace-relative path with / separators: %q", "请使用以工作区为根、用 / 分隔的相对路径，当前值为 %q", name)
	}
	return nil
}

var validID = regexp.MustCompile(`^[a-z0-9][a-z0-9_-]{0,79}$`)

var repoID = regexp.MustCompile(`^[a-zA-Z0-9_-][a-zA-Z0-9._-]*/[a-zA-Z0-9_-][a-zA-Z0-9._-]*$`)

func valid(s string) bool { return validID.MatchString(s) && filepath.IsLocal(s) }
func validLocation(s string) bool {
	return strings.TrimSpace(s) != "" && !strings.ContainsAny(s, "\x00\r\n")
}

func (c config) validate() error {
	if err := validatePatterns(c.Exclude); err != nil {
		return err
	}
	if !valid(c.ID) || c.SchemaVersion != 2 || !validLocation(c.Name) {
		return i18n.Errorf("expected schemaVersion 2, id and name", "需要 schemaVersion 2、有效 id 和工作区名称")
	}
	for key, v := range c.Repositories {
		if !valid(key) || !repoID.MatchString(v) {
			return fmt.Errorf("invalid repository %q (%s)", key, v)
		}
	}
	for key, v := range c.Links {
		if !valid(key) || !valid(v.ID) || v.ID == c.ID || !validLocation(v.Path) || filepath.IsAbs(v.Path) || strings.ContainsAny(v.Path, ":\\") {
			return fmt.Errorf("invalid workspace link %q", key)
		}
	}
	for id, check := range c.Checks {
		if !valid(id) || len(check.Command) == 0 || strings.TrimSpace(check.Command[0]) == "" || strings.TrimSpace(check.Description) == "" {
			return fmt.Errorf("invalid check %q", id)
		}
	}
	return nil
}

func Open(dir string) (*Workspace, error) {
	abs, err := filepath.Abs(dir)
	if err != nil {
		return nil, err
	}
	abs, err = filepath.EvalSymlinks(abs)
	if err != nil {
		return nil, err
	}
	root, err := os.OpenRoot(abs)
	if err != nil {
		return nil, err
	}
	w := &Workspace{root: root}
	if err = w.load(); err != nil {
		root.Close()
		return nil, err
	}
	return w, nil
}
func (w *Workspace) Close() error { return w.root.Close() }
func (w *Workspace) load() error {
	var c config
	if err := readJSON(w.root, configFile, &c); err != nil {
		return err
	}
	if err := c.validate(); err != nil {
		return err
	}
	var local machine
	if err := readJSON(w.root, localFile, &local); err != nil && !errors.Is(err, fs.ErrNotExist) {
		return err
	}
	if err := validatePatterns(local.Exclude); err != nil {
		return err
	}
	for key, v := range local.Links {
		if !valid(key) || !validLocation(v) {
			return fmt.Errorf("invalid local link %q", key)
		}
	}
	for key, v := range local.Repositories {
		if !valid(key) || !validLocation(v) {
			return fmt.Errorf("invalid local repository %q", key)
		}
	}
	w.config, w.local = c, local
	return nil
}

// Serialize structural changes. The lock contains no user data and is never stolen.
func (w *Workspace) lock() (func(), error) {
	const name = ".wk-write.lock"
	if err := createFile(w.root, name, ""); err != nil {
		return nil, err
	}
	unlock := func() { w.root.Remove(name) }
	if err := w.load(); err != nil {
		unlock()
		return nil, err
	}
	return unlock, nil
}
func (w *Workspace) save(c config) error {
	if err := c.validate(); err != nil {
		return err
	}
	data, err := json.MarshalIndent(c, "", "  ")
	if err != nil {
		return err
	}
	if len(data) >= 64<<10 {
		return fmt.Errorf("configuration exceeds 64 KiB")
	}
	st, err := w.root.Lstat(configFile)
	if err != nil {
		return err
	}
	if !st.Mode().IsRegular() || st.Mode().Perm()&0222 == 0 {
		return fmt.Errorf("cannot replace %s", configFile)
	}
	tmp := ".wk-config-" + rand.Text()
	if err := createFile(w.root, tmp, string(data)+"\n"); err != nil {
		return err
	}
	defer w.root.Remove(tmp)
	if err = w.root.Chmod(tmp, st.Mode().Perm()); err != nil {
		return err
	}
	if err = w.root.Rename(tmp, configFile); err != nil {
		return err
	}
	w.config = c
	return nil
}
