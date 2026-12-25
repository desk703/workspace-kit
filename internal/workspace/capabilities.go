package workspace

import (
	"bufio"
	"io"
	"slices"
	"strings"
	"unicode"
	"unicode/utf8"
)

type Capability struct {
	Kind        string `json:"kind"`
	ID          string `json:"id"`
	Domain      string `json:"domain,omitempty"`
	Path        string `json:"path"`
	Description string `json:"description,omitempty"`
}

// Match whole prefixes from longest to shortest. An empty domain means shared.
func capabilityDomain(id string, domains map[string]bool) (string, bool) {
	if !strings.Contains(id, "-") {
		return "", true
	}
	if suffix, ok := strings.CutPrefix(id, "common-"); ok {
		return "", valid(suffix)
	}
	for end := strings.LastIndexByte(id, '-'); end > 0; end = strings.LastIndexByte(id[:end], '-') {
		if domains[id[:end]] {
			return id[:end], valid(id[end+1:])
		}
	}
	return "", false
}

// Only inspect first-level names and guide paths. Defer reading file headers
// until the caller knows which entries it needs.
func (w *Workspace) catalog(kind string, scope []string) ([]Capability, []Finding) {
	var items []Capability
	var issues []Finding
	l := w.Language.Text
	domains := map[string]bool{}
	for _, spec := range []struct{ kind, dir, guide string }{
		{"domain", "domains", "AGENTS.md"}, {"skill", "skills", "SKILL.md"}, {"tool", "tools", "AGENTS.md"},
	} {
		if spec.kind != "domain" && kind != "" && kind != spec.kind {
			continue
		}
		ids, errs, _ := w.scanDirs(spec.dir)
		for _, err := range errs {
			issues = append(issues, Finding{"error", spec.dir, w.Language.Error(err), "discovery.directory", l("Check directory IDs and replace links with real directories.", "核对目录 ID，入口目录不能是链接。")})
		}
		for _, id := range ids {
			base := spec.dir + "/" + id
			c := Capability{Kind: spec.kind, ID: id, Path: base + "/" + spec.guide}
			if spec.kind == "domain" {
				domains[id] = true
				if w.excluded(c.Path) || (kind != "" && kind != "domain") || (len(scope) > 0 && !slices.Contains(scope, id)) {
					continue
				}
			} else {
				if w.excluded(c.Path) {
					continue
				}
				domain, ok := capabilityDomain(id, domains)
				if !ok {
					issues = append(issues, Finding{"error", base, l("Invalid domain prefix or name", "领域前缀或名称无效"), "capability.unknown-domain", l("Use <existing-domain>-<name>, common-<name> or a single word. Update references after renaming.", "请使用已有领域-名称、common-名称或单个词，改名后同步引用。")})
					continue
				}
				if len(scope) > 0 && !slices.Contains(scope, domain) {
					continue
				}
				c.Domain = domain
			}
			if err := w.checkFile(c.Path); err != nil {
				issues = append(issues, Finding{"error", c.Path, w.Language.Error(err), "discovery.guide", l("Provide a regular guide file at this path.", "在此路径提供普通入口文件。")})
				continue
			}
			items = append(items, c)
		}
	}
	return items, issues
}

// Discovery and validation share the same bounded header read. A repeated
// field is ambiguous, even if one occurrence is empty.
func (w *Workspace) guideFields(c Capability) (description, name string) {
	f, err := w.root.Open(c.Path)
	if err != nil {
		return "", ""
	}
	defer f.Close()
	scanner := bufio.NewScanner(io.LimitReader(f, 4096))
	if !scanner.Scan() || scanner.Text() != "---" {
		return "", ""
	}
	var seenDescription, seenName bool
	for scanner.Scan() {
		line := scanner.Text()
		if line == "---" {
			if r := []rune(description); len(r) > 120 {
				description = string(r[:119]) + "…"
			}
			return description, name
		}
		if value, ok := strings.CutPrefix(line, "description:"); ok {
			description = guideValue(value, seenDescription)
			seenDescription = true
		} else if value, ok := strings.CutPrefix(line, "name:"); ok && c.Kind == "skill" {
			name = guideValue(value, seenName)
			seenName = true
		}
	}
	return "", ""
}

func guideValue(value string, repeated bool) string {
	value = strings.TrimSpace(value)
	if repeated || value == "" || !utf8.ValidString(value) || strings.IndexFunc(value, unicode.IsControl) >= 0 {
		return ""
	}
	switch value[0] {
	case '|', '>', '#', '[', '{':
		return ""
	case '"', '\'':
		if len(value) < 2 || value[len(value)-1] != value[0] {
			return ""
		}
		value = strings.TrimSpace(value[1 : len(value)-1])
	}
	return value
}

func (w *Workspace) Find(kind, query string) ([]Capability, []Finding) {
	items, issues := w.catalog(kind, nil)
	matches := []Capability{}
	query = strings.ToLower(query)
	for _, c := range items {
		c.Description, _ = w.guideFields(c)
		if strings.Contains(c.ID, query) || strings.Contains(strings.ToLower(c.Description), query) {
			matches = append(matches, c)
		}
	}
	return matches, issues
}

// Rank names before reading descriptions. A scoped view only includes its
// domains and shared entries. Explicit find always searches the whole workspace.
func (w *Workspace) preview(v *View, domain string) {
	const limit = 6
	v.Commands = append(v.Commands, "wk find")
	var priority []string
	if v.Task != nil {
		domain = v.Task.Domain
		priority = slices.Clone(v.Task.Related)
	}
	if domain != "" {
		priority = append([]string{domain}, priority...)
	}
	if v.Scope == "task" || v.Scope == "domain" {
		priority = append(priority, "")
	}
	items, issues := w.catalog("", priority)
	if len(issues) > 0 {
		v.Warnings = append(v.Warnings, w.Language.Text("Some capabilities were skipped. Run wk check.", "部分能力已跳过，请运行 wk check。"))
	}
	// Interleave kinds within each priority group so a large domain list
	// cannot crowd all skills and tools out of a workspace preview.
	groups := make([]map[string][]Capability, max(1, len(priority)))
	for _, c := range items {
		i := 0
		if len(priority) > 0 {
			key := c.Domain
			if c.Kind == "domain" {
				key = c.ID
			}
			i = slices.Index(priority, key)
		}
		if groups[i] == nil {
			groups[i] = make(map[string][]Capability)
		}
		groups[i][c.Kind] = append(groups[i][c.Kind], c)
	}
	v.MoreCapabilities = len(items) > limit
	for _, group := range groups {
		for i := 0; ; i++ {
			before := len(v.Capabilities)
			for _, kind := range []string{"domain", "skill", "tool"} {
				if i >= len(group[kind]) {
					continue
				}
				c := group[kind][i]
				c.Description, _ = w.guideFields(c)
				v.Capabilities = append(v.Capabilities, c)
				if len(v.Capabilities) == limit {
					return
				}
			}
			if len(v.Capabilities) == before {
				break
			}
		}
	}
}
