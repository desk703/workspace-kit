package workspace

import (
	"fmt"
	"os"
	"path/filepath"
	"strings"
	"testing"
	"unicode/utf8"
)

func TestCapabilityScope(t *testing.T) {
	dir := t.TempDir()
	w := openTemp(t, dir)
	for _, d := range []string{"order", "order-risk", "other"} {
		put(t, dir, "domains/"+d+"/AGENTS.md", d)
	}
	for _, s := range []string{"verify", "order-risk-review", "other-check", "order-plan"} {
		put(t, dir, "skills/"+s+"/SKILL.md", "---\r\nname: "+s+"\r\ndescription: \"Quick check\"\r\n---\r\nprivate")
	}
	put(t, dir, "tools/common-log/AGENTS.md", "---\ndescription: Filter logs\n---\nprivate")
	makeTask(t, w, "review", "general", Change{Domain: str("order-risk"), Related: str("order")})
	v, err := w.View("task/review")
	must(t, err)
	items := v.Capabilities
	if len(items) != 6 || items[0].ID != "order-risk" || items[1].Domain != "order-risk" || items[2].ID != "order" || items[3].Domain != "order" || items[4].ID != "verify" || items[5].ID != "common-log" || v.MoreCapabilities {
		t.Fatal(items)
	}
	v, err = w.View("domains/order")
	must(t, err)
	if len(v.Capabilities) != 4 || v.Capabilities[0].ID != "order" || v.Capabilities[1].ID != "order-plan" {
		t.Fatal(v)
	}
	all, issues := w.Find("", "Quick Check")
	if len(issues) > 0 || len(all) != 4 || all[0].Description != "Quick check" {
		t.Fatal(all, issues)
	}
	if body, _ := w.Find("", "private"); len(body) != 0 {
		t.Fatal(body)
	}
	if got, _ := w.Find("tool", "logs"); len(got) != 1 || got[0].Description != "Filter logs" {
		t.Fatal(got)
	}
	for i := range 48 {
		put(t, dir, fmt.Sprintf("skills/order-test%d/SKILL.md", i), "---\ndescription: "+strings.Repeat("一", 300)+"\n---")
	}
	v, err = w.View(".")
	must(t, err)
	if len(v.Capabilities) != 6 || !v.MoreCapabilities || v.Capabilities[2].Kind != "tool" {
		t.Fatal(v)
	}
	all, issues = w.Find("skill", "一")
	if len(issues) > 0 || len(all) != 48 || utf8.RuneCountInString(all[0].Description) != 120 {
		t.Fatal(len(all), issues)
	}
}

func TestCapabilityGuideBoundary(t *testing.T) {
	dir := t.TempDir()
	w := openTemp(t, dir)
	put(t, dir, "skills/starter/SKILL.md", "# Guide\n\nPlain intro")
	put(t, dir, "skills/starter/scripts/ignored/SKILL.md", "nested")
	put(t, dir, "tools/.private/AGENTS.md", "hidden")
	put(t, dir, "tools/report/AGENTS.md", strings.Repeat("\n", 4096)+"too far")
	put(t, dir, "skills/broken/SKILL.md", "---\ndescription: bad\n")
	put(t, dir, "tools/test/AGENTS.md", "---\ndescription: \x1b[31mcontrol\n---")
	all, issues := w.Find("", "")
	if len(issues) != 0 || len(all) != 4 {
		t.Fatal(all, issues)
	}
	for _, c := range all {
		if c.Description != "" {
			t.Fatal(c)
		}
	}
	if v := w.Check(); !v.OK || len(v.Findings) != 4 {
		t.Fatal(v)
	}
	outside := t.TempDir()
	put(t, outside, "AGENTS.md", "secret")
	if err := os.Symlink(outside, filepath.Join(dir, "tools", "remote")); err != nil {
		t.Skip(err)
	}
	must(t, os.Mkdir(filepath.Join(dir, "tools", "linked"), 0755))
	must(t, os.Symlink(filepath.Join(outside, "AGENTS.md"), filepath.Join(dir, "tools", "linked", "AGENTS.md")))
	if hits, issues := w.Find("", "secret"); len(hits) != 0 || len(issues) != 2 || w.Check().OK {
		t.Fatal(hits, issues)
	}
}

func TestInitPreservesLocalRules(t *testing.T) {
	dir := t.TempDir()
	put(t, dir, "README.md", "legacy")
	put(t, dir, ".gitignore", "my-rules")
	put(t, dir, "AGENTS.md", "custom")
	w := openTemp(t, dir)
	for name, want := range map[string]string{"README.md": "legacy", ".gitignore": "my-rules", "AGENTS.md": "custom"} {
		b, err := os.ReadFile(filepath.Join(dir, name))
		must(t, err)
		if string(b) != want {
			t.Fatal(name)
		}
	}
	if v := w.Check(); !v.OK {
		t.Fatal(v)
	}
}

func TestDescriptionHeader(t *testing.T) {
	dir := t.TempDir()
	w := openTemp(t, dir)
	for _, header := range []string{"description:", "description: |\n  prose", "description: ok\ndescription: duplicate", "other:\n  description: nested", "description: 'unfinished", "description: " + strings.Repeat("a", 4096)} {
		put(t, dir, "domains/news/AGENTS.md", "---\n"+header+"\n---\n\ndescription: body")
		hits, issues := w.Find("domain", "")
		v := w.Check()
		if len(issues) > 0 || len(hits) != 1 || hits[0].Description != "" || !v.OK || len(v.Findings) != 1 || v.Findings[0].Code != "discovery.description" {
			t.Fatal(hits, issues, v)
		}
	}
}

func TestOptionalSkillName(t *testing.T) {
	dir := t.TempDir()
	w := openTemp(t, dir)
	const file = "skills/starter/SKILL.md"
	for _, header := range []string{"", "name: starter", "name: \" starter \"", "name: 'starter'", "name: other\nname: again", "  name: nested", "name: |\n  other", "name: 'unfinished"} {
		put(t, dir, file, "---\ndescription: Hello\n"+header+"\n---\nname: body\n")
		if v := w.Check(); len(v.Findings) != 0 {
			t.Fatalf("%q: %v", header, v)
		}
	}
	put(t, dir, file, "---\nname: other\ndescription: |\n---\n")
	if v := w.Check(); !v.OK || len(v.Findings) != 2 || v.Findings[0].Code != "discovery.description" || v.Findings[1].Code != "skill.name" {
		t.Fatal(v)
	}
}
