// Package workspace reads a single local workspace. Inspection never executes project code.
package workspace

import (
	"bytes"
	"encoding/json"
	"errors"
	"io"
	"io/fs"
	"maps"
	"os"
	"path"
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

type Settings struct {
	TaskTemplate       string            `json:"taskTemplate,omitempty"`
	RepositoryManifest string            `json:"repositoryManifest,omitempty"`
	Exclude            []string          `json:"exclude,omitempty"`
	SkillsDir          string            `json:"skillsDir,omitempty"`
	Checks             map[string]Check  `json:"checks,omitempty"`
	Repositories       map[string]string `json:"repositories,omitempty"`
	SchemaVersion      int               `json:"schemaVersion"`
	TasksDir           string            `json:"tasksDir,omitempty"`
	Guide              string            `json:"guide,omitempty"`
	StatusAliases      map[string]string `json:"statusAliases,omitempty"`
}

type config struct {
	Settings
	Name     string `json:"name,omitempty"`
	Workflow string `json:"workflow,omitempty"`
}

func readSmall(root *os.Root, name string) ([]byte, error) {
	info, err := root.Stat(name)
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

func overlay[T any](base, override map[string]T) map[string]T {
	if base == nil {
		return override
	}
	maps.Copy(base, override)
	return base
}

func load(root *os.Root) (config, error) {
	var c config
	if _, err := root.Lstat(configFile); errors.Is(err, fs.ErrNotExist) {
		c.SchemaVersion = 1
	} else if err != nil {
		return c, err
	} else if err := readJSON(root, configFile, &c); err != nil {
		return c, err
	}
	if c.SchemaVersion != 1 {
		return c, i18n.Errorf("%s: expected schemaVersion 1", "%s：需要 schemaVersion 1", configFile)
	}
	if c.Name == "" {
		c.Name = filepath.Base(root.Name())
	}
	if c.Workflow != "" {
		if err := validatePath(c.Workflow); err != nil {
			return c, err
		}
		var base Settings
		if err := readJSON(root, c.Workflow, &base); err != nil {
			return c, err
		}
		if base.SchemaVersion != 1 {
			return c, i18n.Errorf("%s: expected schemaVersion 1", "%s：需要 schemaVersion 1", c.Workflow)
		}
		if c.TaskTemplate == "" {
			c.TaskTemplate = base.TaskTemplate
		}
		if c.RepositoryManifest == "" {
			c.RepositoryManifest = base.RepositoryManifest
		}
		c.Exclude = append(base.Exclude, c.Exclude...)
		if c.TasksDir == "" {
			c.TasksDir = base.TasksDir
		}
		if c.Guide == "" {
			c.Guide = base.Guide
		}
		if c.SkillsDir == "" {
			c.SkillsDir = base.SkillsDir
		}
		c.StatusAliases = overlay(base.StatusAliases, c.StatusAliases)
		c.Checks = overlay(base.Checks, c.Checks)
		c.Repositories = overlay(base.Repositories, c.Repositories)
	}
	for _, name := range []string{c.TaskTemplate, c.RepositoryManifest} {
		if name != "" {
			if err := validatePath(name); err != nil {
				return c, err
			}
		}
	}
	for _, pattern := range c.Exclude {
		if _, err := path.Match(pattern, ""); err != nil || pattern == "" || strings.ContainsAny(pattern, "/\\") {
			return c, i18n.Errorf("invalid directory name pattern %q", "目录匹配规则 %q 无效", pattern)
		}
	}
	if c.SkillsDir == "" {
		c.SkillsDir = "skills"
	}
	if err := validatePath(c.SkillsDir); err != nil {
		return c, err
	}
	for k, v := range c.Repositories {
		if strings.TrimSpace(k) == "" {
			return c, i18n.Errorf("empty repository name", "仓库名不能为空")
		}
		if err := validatePath(v); err != nil {
			return c, err
		}
	}
	for id, check := range c.Checks {
		if !validID.MatchString(id) || len(check.Command) == 0 || strings.TrimSpace(check.Command[0]) == "" || strings.TrimSpace(check.Description) == "" {
			return c, i18n.Errorf("invalid check %q: expected a valid id, description and command array", "检查项 %q 无效，请提供有效 ID、说明和命令数组", id)
		}
	}
	if c.TasksDir != "" {
		if err := validatePath(c.TasksDir); err != nil {
			return c, err
		}
	}
	if c.Guide != "" {
		if err := validatePath(c.Guide); err != nil {
			return c, err
		}
		info, err := root.Stat(c.Guide)
		if err != nil {
			return c, err
		}
		if !info.Mode().IsRegular() {
			return c, i18n.Errorf("%s: expected a guide file", "%s：需要指南文件", c.Guide)
		}
	}
	for k, v := range c.StatusAliases {
		if strings.TrimSpace(k) == "" || standard[k] != "" || standard[v] != v || v == "" {
			return c, i18n.Errorf("invalid status alias %q -> %q", "状态别名 %q → %q 无效", k, v)
		}
	}
	return c, nil
}

func (c config) taskDir() string {
	if c.TasksDir == "" {
		return "task"
	}
	return c.TasksDir
}

func (c config) excluded(name string) bool {
	for _, pattern := range c.Exclude {
		if ok, _ := path.Match(pattern, name); ok {
			return true
		}
	}
	return false
}
