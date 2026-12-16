package workspace

import (
	"bufio"
	"errors"
	"fmt"
	"io"
	"io/fs"
	"path"
	"regexp"
	"strings"
	"unicode/utf8"
)

type Skill struct {
	Name        string `json:"name"`
	Path        string `json:"path"`
	Description string `json:"description,omitempty"`
	Problem     string `json:"problem,omitempty"`
	Body        string `json:"body,omitempty"`
}

var skillName = regexp.MustCompile(`^[a-z0-9]+(-[a-z0-9]+)*$`)

func (w *Workspace) NewSkill(name string) (Skill, error) {
	if !w.accept(name) || len(name) > 64 || !skillName.MatchString(name) {
		return Skill{}, errors.New("invalid or excluded Skill name")
	}
	if err := w.directory(w.SkillsDir, true); err != nil {
		return Skill{}, err
	}
	dir := path.Join(w.SkillsDir, name)
	if err := w.root.Mkdir(dir, 0755); err != nil {
		return Skill{}, err
	}
	body := "---\nname: " + name + "\ndescription: 请填写适用场景\n---\n\n# " + name + "\n\n## 执行步骤\n\n## 验证要求\n"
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
		return nil, errors.New("missing front matter")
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
			return nil, fmt.Errorf("duplicate %s", key)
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
	return nil, errors.New("unterminated front matter")
}

func (w *Workspace) Skill(name string, full bool) (Skill, error) {
	if !w.accept(name) {
		return Skill{}, errors.New("invalid or excluded Skill")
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
		s.Problem = err.Error()
	case !skillName.MatchString(name) || len(name) > 64:
		s.Problem = "invalid directory name"
	case meta["name"] != name:
		s.Problem = "name must match directory"
	case strings.TrimSpace(s.Description) == "" || s.Description == "请填写适用场景":
		s.Problem = "provide a description"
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
			s.Problem = err.Error()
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
		return "", errors.New("expected a regular SKILL.md")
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
			return "", errors.New("expected UTF-8 front matter")
		}
		last := line == "---" && header.Len() > 0
		header.WriteString(line + "\n")
		if last {
			break
		}
	}
	return header.String(), scan.Err()
}
