package workspace

import (
	"encoding/json"
	"path"
	"strings"
	"unicode/utf8"

	"github.com/desk703/workspace-kit/internal/i18n"
)

// Only direct repositories use paths relative to this workspace. Other fields
// (such as a parent registry's child workspaces) belong to the manifest owner.
func (w *Workspace) repositories(identities map[string]string) (map[string]string, error) {
	repos := map[string]string{}
	if w.RepositoryManifest != "" {
		data, err := readSmall(w.root, w.RepositoryManifest)
		if err != nil {
			return nil, err
		}
		var manifest struct {
			SchemaVersion int
			Repos         []struct{ ID, Path string }
		}
		if err := json.Unmarshal(data, &manifest); err != nil {
			return nil, i18n.Errorf("%s: %w", "%s：%w", w.RepositoryManifest, err)
		}
		if manifest.SchemaVersion != 1 || manifest.Repos == nil {
			return nil, i18n.Errorf("%s: expected schemaVersion 1 and repos array", "%s：需要 schemaVersion 1 和 repos 数组", w.RepositoryManifest)
		}
		for _, repo := range manifest.Repos {
			if err := validatePath(repo.ID); err != nil {
				return nil, err
			}
			if err := validatePath(repo.Path); err != nil {
				return nil, err
			}
			name := path.Base(repo.ID)
			if repos[name] != "" {
				return nil, i18n.Errorf("%s: duplicate repository name %q", "%s：仓库名 %q 重复", w.RepositoryManifest, name)
			}
			repos[name] = repo.Path
			if identities != nil {
				identities[name] = repo.ID
			}
		}
	}
	return overlay(repos, w.Repositories), nil
}

// Render the two common header prompts without changing professional sections.
func (w *Workspace) newCard(id string, kind *string) (string, Task, error) {
	body := "# " + id + "\n\n- Status: planned\n- Next:\n\n## Current work\n\n## Goal\n\n## Acceptance\n\n## Evidence\n"
	if w.TaskTemplate != "" {
		data, err := readSmall(w.root, w.TaskTemplate)
		if err != nil {
			return "", Task{}, err
		}
		if !utf8.Valid(data) {
			return "", Task{}, i18n.Errorf("%s: expected UTF-8", "%s：文件需使用 UTF-8 编码", w.TaskTemplate)
		}
		body = strings.NewReplacer("<task-id>", id, "<任务名称>", id).Replace(string(data))
		lines := strings.Split(body, "\n")
		for i, line := range lines {
			s := strings.TrimSpace(line)
			if endOfHeader(s) {
				break
			}
			switch {
			case strings.HasPrefix(s, "- 当前状态（") && strings.HasSuffix(s, "）"):
				lines[i] = "- 当前状态：计划中"
			case strings.HasPrefix(s, "- 下一步（") && strings.HasSuffix(s, "）"),
				strings.HasPrefix(s, "- 下一步：<") && strings.HasSuffix(s, ">"):
				lines[i] = "- 下一步："
			}
		}
		body = strings.Join(lines, "\n")
	}
	if kind != nil {
		var err error
		body, err = w.edit(body, Change{Kind: kind, AddFields: true})
		if err != nil {
			return "", Task{}, err
		}
	}
	t, err := parse(strings.NewReader(body), w.StatusAliases)
	if err != nil {
		return "", Task{}, err
	}
	if t.Status != "planned" {
		return "", Task{}, i18n.Errorf("%s: template must start with one planned status", "%s：模板开头应有且仅有一个 planned 状态", w.TaskTemplate)
	}
	return body, t, nil
}
