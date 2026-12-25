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

// Only inspect the first level. Never open scripts, referenced files or linked
// workspaces. Checking the catalog doesn't need to read any guide contents.
func (w *Workspace) catalog(kind string, scope []string) ([]Capability, []Finding) {
	var items []Capability
	var issues []Finding
	names, errs, _ := w.scanDirs("domains")
	for _, err := range errs {
		issues = append(issues, Finding{"error", "domains", w.Language.Error(err)})
	}
	domains := map[string]bool{}
	for _, id := range names {
		domains[id] = true
	}
	for _, spec := range []struct{ kind, dir, guide string }{
		{"skill", "skills", "SKILL.md"}, {"tool", "tools", "AGENTS.md"},
	} {
		if kind != "" && kind != spec.kind || w.excluded(spec.guide) {
			continue
		}
		ids, errs, _ := w.scanDirs(spec.dir)
		for _, err := range errs {
			issues = append(issues, Finding{"error", spec.dir, w.Language.Error(err)})
		}
		for _, id := range ids {
			base := spec.dir + "/" + id
			domain, ok := capabilityDomain(id, domains)
			if !ok {
				issues = append(issues, Finding{"error", base, w.Language.Text("Expected <existing-domain>-<name>, common-<name> or a single word", "请使用已有领域-名称、common-名称或单个词")})
				continue
			}
			if len(scope) > 0 && !slices.Contains(scope, domain) {
				continue
			}
			guide := base + "/" + spec.guide
			if err := w.checkFile(guide); err != nil {
				issues = append(issues, Finding{"error", guide, w.Language.Error(err)})
				continue
			}
			items = append(items, Capability{Kind: spec.kind, ID: id, Domain: domain, Path: guide})
		}
	}
	return items, issues
}

// A best-effort hint, never an instruction or a prerequisite for discovery.
// Accept simple SKILL.md front matter or the first prose line after a title.
func (w *Workspace) description(c Capability) string {
	f, err := w.root.Open(c.Path)
	if err != nil {
		return ""
	}
	defer f.Close()
	scanner := bufio.NewScanner(io.LimitReader(f, 4096))
	first, header := true, false
	for scanner.Scan() {
		line := strings.TrimSpace(scanner.Text())
		if first && c.Kind == "skill" && line == "---" {
			first = false
			header = true
			continue
		}
		first = false
		if header {
			if line == "---" {
				header = false
				continue
			}
			value, ok := strings.CutPrefix(line, "description:")
			if !ok {
				continue
			}
			line = strings.Trim(strings.TrimSpace(value), "'\"")
			if strings.HasPrefix(line, ">") || strings.HasPrefix(line, "|") {
				return ""
			}
		}
		if line == "" || strings.HasPrefix(line, "#") {
			continue
		}
		if strings.HasPrefix(line, "```") || strings.HasPrefix(line, "~~~") || strings.HasPrefix(line, "<!--") || !utf8.ValidString(line) {
			return ""
		}
		line = strings.Join(strings.Fields(line), " ")
		if strings.IndexFunc(line, unicode.IsControl) >= 0 {
			return ""
		}
		if r := []rune(line); len(r) > 120 {
			return string(r[:119]) + "…"
		}
		return line
	}
	return ""
}

func (w *Workspace) Find(kind, query string) ([]Capability, []Finding) {
	items, issues := w.catalog(kind, nil)
	matches := []Capability{}
	query = strings.ToLower(query)
	for _, c := range items {
		c.Description = w.description(c)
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
	// Alternate the two sorted kinds so a long list of skills cannot crowd
	// all tools out of the same priority group.
	split := slices.IndexFunc(items, func(c Capability) bool { return c.Kind == "tool" })
	if split > 0 {
		skills, tools := items[:split], items[split:]
		items = make([]Capability, 0, len(items))
		for i := range max(len(skills), len(tools)) {
			if i < len(skills) {
				items = append(items, skills[i])
			}
			if i < len(tools) {
				items = append(items, tools[i])
			}
		}
	}
	slices.SortStableFunc(items, func(a, b Capability) int {
		return slices.Index(priority, a.Domain) - slices.Index(priority, b.Domain)
	})
	if len(items) > limit {
		items = items[:limit]
		v.MoreCapabilities = true
	}
	for i := range items {
		items[i].Description = w.description(items[i])
	}
	v.Capabilities = items
}
