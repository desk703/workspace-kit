package workspace

import (
	"bufio"
	"errors"
	"io"
	"io/fs"
	"path"
	"regexp"
	"strings"
	"unicode/utf8"

	"github.com/desk703/workspace-kit/internal/i18n"
)

type Skill struct {
	Name        string `json:"name"`
	Path        string `json:"path"`
	Description string `json:"description,omitempty"`
	Problem     string `json:"problem,omitempty"`
	Body        string `json:"body,omitempty"`
}

const descriptionPlaceholder = "Describe when to use this skill"

var skillName = regexp.MustCompile(`^[a-z0-9]+(-[a-z0-9]+)*$`)

func (w *Workspace) NewSkill(name string) (Skill, error) {
	if !w.accept(name) || len(name) > 64 || !skillName.MatchString(name) {
		return Skill{}, i18n.Errorf("invalid or excluded Skill name", "技能名称无效或已被排除")
	}
	if err := w.directory(w.SkillsDir, true); err != nil {
		return Skill{}, err
	}
	dir := path.Join(w.SkillsDir, name)
	if err := w.root.Mkdir(dir, 0755); err != nil {
		return Skill{}, err
	}
	body := "---\nname: " + name + "\ndescription: " + descriptionPlaceholder + "\n---\n\n# " + name + "\n\n## Steps\n\n## Verification\n"
	if err := createFile(w.root, dir+"/SKILL.md", body); err != nil {
		w.root.Remove(dir)
		return Skill{}, err
	}
	return w.Skill(name, false)
}

// Read the two portable front matter keys. Other YAML is opaque to wk.
func metadata(body string) (map[string]string, error) {
	lines := strings.Split(strings.ReplaceAll(strings.TrimPrefix(body, "\uFEFF"), "\r\n", "\n"), "\n")
	if lines[0] != "---" {
		return nil, i18n.Errorf("missing front matter", "缺少文件头元数据")
	}
	fields := map[string]string{}
	for i := 1; i < len(lines); i++ {
		line := lines[i]
		if line == "---" {
			return fields, nil
		}
		key, val, ok := strings.Cut(line, ":")
		if !ok || (key != "name" && key != "description") {
			continue
		}
		if _, ok := fields[key]; ok {
			return nil, i18n.Errorf("duplicate %s", "%s 重复", key)
		}
		val = strings.TrimSpace(val)
		if val == ">" || val == "|" || val == ">-" || val == "|-" {
			var parts []string
			for i+1 < len(lines) && (strings.HasPrefix(lines[i+1], " ") || lines[i+1] == "") {
				i++
				parts = append(parts, strings.TrimSpace(lines[i]))
			}
			val = strings.TrimSpace(strings.Join(parts, " "))
		}
		fields[key] = strings.Trim(val, "\"'")
	}
	return nil, i18n.Errorf("unterminated front matter", "文件头元数据缺少结束标记")
}

func (w *Workspace) Skill(name string, full bool) (Skill, error) {
	if !w.accept(name) {
		return Skill{}, i18n.Errorf("invalid or excluded Skill", "技能无效或已被排除")
	}
	s := Skill{Name: name, Path: path.Join(w.SkillsDir, name, "SKILL.md")}
	var body string
	var err error
	if full {
		body, err = w.document(s.Path)
	} else {
		body, err = w.skillHeader(s.Path)
	}
	if err != nil {
		return s, err
	}
	if full {
		s.Body = body
	}
	meta, err := metadata(body)
	s.Description = meta["description"]
	switch {
	case err != nil:
		s.Problem = w.Language.Error(err)
	case !skillName.MatchString(name) || len(name) > 64:
		s.Problem = w.Language.Text("invalid directory name", "目录名称无效")
	case meta["name"] != name:
		s.Problem = w.Language.Text("name must match directory", "name 必须与目录名称一致")
	case strings.TrimSpace(s.Description) == "" || s.Description == "请填写适用场景" || s.Description == descriptionPlaceholder:
		s.Problem = w.Language.Text("provide a description", "请填写技能描述")
	}
	return s, nil
}

func (w *Workspace) Skills() ([]Skill, error) {
	result := []Skill{}
	if err := w.directory(w.SkillsDir, false); err != nil {
		if errors.Is(err, fs.ErrNotExist) {
			return result, nil
		}
		return nil, err
	}
	entries, err := fs.ReadDir(w.root.FS(), w.SkillsDir)
	if err != nil {
		return nil, err
	}
	for _, entry := range entries {
		name := entry.Name()
		if !w.accept(name) || !entry.IsDir() {
			continue
		}
		s, err := w.Skill(name, false)
		if errors.Is(err, fs.ErrNotExist) {
			continue
		} // shared resources are not Skills
		if err != nil {
			s.Problem = w.Language.Error(err)
		}
		result = append(result, s)
	}
	return result, nil
}

// Listing a Skill must not load its instructions or assets.
func (w *Workspace) skillHeader(name string) (string, error) {
	if err := w.directory(path.Dir(name), false); err != nil {
		return "", err
	}
	info, err := w.root.Lstat(name)
	if err != nil {
		return "", err
	}
	if !info.Mode().IsRegular() {
		return "", i18n.Errorf("expected a regular SKILL.md", "SKILL.md 必须是普通文件")
	}
	file, err := w.root.Open(name)
	if err != nil {
		return "", err
	}
	defer file.Close()
	scan := bufio.NewScanner(io.LimitReader(file, 64<<10))
	var header strings.Builder
	for scan.Scan() {
		line := scan.Text()
		if !utf8.ValidString(line) {
			return "", i18n.Errorf("expected UTF-8 front matter", "文件头元数据需使用 UTF-8 编码")
		}
		last := line == "---" && header.Len() > 0
		header.WriteString(line + "\n")
		if last {
			break
		}
	}
	return header.String(), scan.Err()
}
