package main

import (
	"encoding/json"
	"maps"
	"os"
	"path/filepath"
	"slices"
	"strings"
	"testing"

	"github.com/desk703/workspace-kit/internal/workspace"
)

func TestFindExamples(t *testing.T) {
	root := exampleTree(t)
	for _, team := range []string{"team", "team-en"} {
		t.Run(team, func(t *testing.T) {
			dir := filepath.Join(root, team)
			t.Chdir(filepath.Join(dir, "task", "first-review", "docs"))
			before := snapshot(t, root)
			all := result[[]workspace.Capability](t, "find")
			if len(all) != 4 || all[0].ID != "publishing" || all[1].ID != "research" || all[2].ID != "research-verify" || all[2].Domain != "research" || all[2].Path != "skills/research-verify/SKILL.md" || all[3].ID != "common-ratio" || all[3].Domain != "" || all[3].Path != "tools/common-ratio/AGENTS.md" {
				t.Fatal(all)
			}
			view := result[workspace.View](t)
			if !slices.Contains(view.Commands, "wk find") || !slices.Equal(view.Capabilities, all) {
				t.Fatal(view)
			}
			for i, keyword := range map[string][]string{"team": {"发布权限", "原始资料", "分母", "人群"}, "team-en": {"PERMISSIONS", "verification", "SURVEY", "percentage with"}}[team] {
				got := result[[]workspace.Capability](t, "find", keyword, "--kind", all[i].Kind)
				if !slices.Equal(got, all[i:i+1]) {
					t.Fatal(keyword, got)
				}
			}
			if got := result[[]workspace.Capability](t, "find", "research", "--kind", "tool"); got == nil || len(got) != 0 {
				t.Fatal(got)
			}
			out, _ := invokeWK(t, 0, "find", "--kind", "tool")
			if !strings.Contains(out, all[3].Path) || strings.Contains(out, "SKILL.md") {
				t.Fatal(out)
			}
			invokeWK(t, 2, "find", "--kind", "script")
			invokeWK(t, 2, "find", "extra", "argument")
			if !maps.Equal(before, snapshot(t, root)) {
				t.Fatal("query modified fixture")
			}
		})
	}
}

func TestInvalidCapabilities(t *testing.T) {
	t.Chdir(t.TempDir())
	invokeWK(t, 0, "workspace", "init")
	writeFixture(t, "domains/order/AGENTS.md", "---\ndescription: Order\n---")
	writeFixture(t, "tools/order-detail/AGENTS.md", "---\ndescription: Read orders.\n---")
	writeFixture(t, "skills/oder-debug/SKILL.md", "typo")
	writeFixture(t, "tools/common-legacy/README.md", "wrong entry point")
	writeFixture(t, "tools/Bad/AGENTS.md", "bad id")
	raw, _ := invokeWK(t, 1, "check", "--json")
	var validation struct{ Result workspace.Validation }
	if err := json.Unmarshal([]byte(raw), &validation); err != nil || validation.Result.OK || len(validation.Result.Findings) != 3 {
		t.Fatal(err, raw)
	}
	for _, path := range []string{"skills/oder-debug", "tools/common-legacy/AGENTS.md", "Bad"} {
		if !strings.Contains(raw, path) {
			t.Fatal(path, raw)
		}
	}
	raw, _ = invokeWK(t, 0, "find", "--json")
	var found struct {
		Incomplete bool
		Warnings   []string
		Result     []workspace.Capability
	}
	if err := json.Unmarshal([]byte(raw), &found); err != nil || !found.Incomplete || len(found.Warnings) != 3 || len(found.Result) != 2 || found.Result[1].ID != "order-detail" {
		t.Fatal(err, raw)
	}
	invokeWK(t, 0, "find")
	invokeWK(t, 0)
	if err := os.Rename("skills/oder-debug", "skills/order-debug"); err != nil {
		t.Fatal(err)
	}
	if err := os.Rename("tools/Bad", "tools/review"); err != nil {
		t.Fatal(err)
	}
	writeFixture(t, "tools/common-legacy/AGENTS.md", "")
	v := result[workspace.Validation](t, "check")
	if !v.OK || len(v.Findings) != 3 {
		t.Fatal(v)
	}
	for _, issue := range v.Findings {
		if issue.Level != "warning" || issue.Code != "discovery.description" || issue.Suggestion == "" {
			t.Fatal(issue)
		}
		writeFixture(t, issue.Path, "---\ndescription: Valid entry\n---\n"+fixtureText(t, issue.Path))
	}
	if clean := result[workspace.Validation](t, "check"); !clean.OK || len(clean.Findings) != 0 {
		t.Fatal(clean)
	}
	if items := result[[]workspace.Capability](t, "find"); len(items) != 5 {
		t.Fatal(items)
	}
}

func TestCloneFreshWorkspace(t *testing.T) {
	dir := t.TempDir()
	t.Chdir(dir)
	invokeWK(t, 0, "workspace", "init", "--id", "studio")
	if _, err := os.Stat("README.md"); !os.IsNotExist(err) {
		t.Fatal(err)
	}
	if !strings.Contains(fixtureText(t, "AGENTS.md"), "wk find") {
		t.Fatal("missing discovery guide")
	}
	gitAt(t, dir, "init", "-q")
	invokeWK(t, 0, "task", "new", "shared", "--kind", "dev")
	gitAt(t, dir, "add", ".")
	gitAt(t, dir, "commit", "-qm", "fixture")
	for _, p := range []string{"workspace-kit.local.json", "local/db", "repos/a/HEAD", "task/shared/local/draft", "task/shared/repos/r/a", "archive/past/local/file", "archive/past/repos/a/file"} {
		writeFixture(t, p, "{}")
	}
	if paths := gitAt(t, dir, "status", "--porcelain", "--untracked-files=all"); paths != "" {
		t.Fatal(paths)
	}
	clone := t.TempDir()
	gitAt(t, dir, "clone", "-q", dir, clone)
	t.Chdir(clone)
	invokeWK(t, 0, "check")
	invokeWK(t, 0, "task", "show", "shared")
	for _, path := range []string{"local", "workspace-kit.local.json", "repos", "task/shared/local", "task/shared/repos"} {
		if _, err := os.Stat(path); !os.IsNotExist(err) {
			t.Fatal(path, err)
		}
	}
	writeFixture(t, "local/db", "different")
	if fixtureText(t, filepath.Join(dir, "local/db")) != "{}" {
		t.Fatal("shared runtime data")
	}
}

func TestCheckGuideRepair(t *testing.T) {
	t.Chdir(t.TempDir())
	invokeWK(t, 0, "workspace", "init")
	writeFixture(t, "domains/design/notes.md", "private details")
	writeFixture(t, "tools/desgn-review/AGENTS.md", "---\ndescription: Review details\n---")
	for _, lang := range []string{"en", "zh"} {
		raw, _ := invokeWK(t, 1, "check", "--json", "--lang", lang)
		var got struct{ Result workspace.Validation }
		if err := json.Unmarshal([]byte(raw), &got); err != nil {
			t.Fatal(err)
		}
		want := map[string]string{"discovery.guide": "domains/design/AGENTS.md", "capability.unknown-domain": "tools/desgn-review"}
		for _, f := range got.Result.Findings {
			if f.Level != "error" || want[f.Code] != f.Path || f.Message == "" || f.Suggestion == "" {
				t.Fatal(f)
			}
			delete(want, f.Code)
		}
		if len(want) != 0 || got.Result.OK {
			t.Fatal(raw)
		}
	}
	writeFixture(t, "domains/design/AGENTS.md", "---\ndescription: Interface design\n---")
	if err := os.Rename("tools/desgn-review", "tools/design-review"); err != nil {
		t.Fatal(err)
	}
	if got := result[workspace.Validation](t, "check"); !got.OK || len(got.Findings) != 0 {
		t.Fatal(got)
	}
	if items := result[[]workspace.Capability](t, "find", "design"); len(items) != 2 || items[1].Domain != "design" {
		t.Fatal(items)
	}
}

func TestLocalGitIsolation(t *testing.T) {
	dir := t.TempDir()
	gitAt(t, dir, "init", "-q")
	root := filepath.Join(dir, "nested")
	if err := os.Mkdir(root, 0755); err != nil {
		t.Fatal(err)
	}
	t.Chdir(root)
	invokeWK(t, 0, "workspace", "init")
	invokeWK(t, 0, "task", "new", "one")
	invokeWK(t, 0, "task", "new", "past")
	invokeWK(t, 0, "task", "archive", "past")
	rules := fixtureText(t, ".gitignore")
	writeFixture(t, ".gitignore", rules+"!/task/one/local/\n")
	if v := result[workspace.Validation](t, "check", "--git"); !v.OK || len(v.Findings) != 1 || v.Findings[0].Path != "task/one/local/" || v.Findings[0].Code != "local.ignore" {
		t.Fatal(v)
	}
	writeFixture(t, ".gitignore", "")
	if v := result[workspace.Validation](t, "check", "--git"); !v.OK || len(v.Findings) != 7 {
		t.Fatal(v)
	}
	for _, path := range []string{"workspace-kit.local.json", "local/private-db", "repos/private-repo/data", "task/one/local/private-draft", "archive/past/repos/private-repo/data"} {
		writeFixture(t, path, "{}")
		gitAt(t, root, "add", "-f", path)
	}
	writeFixture(t, ".gitignore", rules)
	if v := result[workspace.Validation](t, "check"); !v.OK || len(v.Findings) != 0 {
		t.Fatal(v)
	}
	before := gitAt(t, root, "ls-files", "--stage")
	raw, _ := invokeWK(t, 1, "check", "--git", "--json")
	var got struct{ Result workspace.Validation }
	if err := json.Unmarshal([]byte(raw), &got); err != nil || got.Result.OK || len(got.Result.Findings) != 5 || strings.Contains(raw, "private-") {
		t.Fatal(err, raw)
	}
	for _, f := range got.Result.Findings {
		if f.Code != "local.tracked" || f.Level != "error" || f.Suggestion == "" {
			t.Fatal(f)
		}
	}
	if gitAt(t, root, "ls-files", "--stage") != before {
		t.Fatal("index changed")
	}
	gitAt(t, root, "rm", "--cached", "-r", "--", "local", "repos", "archive/past/repos", "task/one/local", "workspace-kit.local.json")
	if v := result[workspace.Validation](t, "check", "--git"); !v.OK || len(v.Findings) != 0 || fixtureText(t, "local/private-db") != "{}" {
		t.Fatal(v)
	}
}

func expectFinding(t *testing.T, level, code, path string, options ...string) {
	t.Helper()
	exit := 0
	if level == "error" {
		exit = 1
	}
	out, _ := invokeWK(t, exit, append([]string{"check", "--json"}, options...)...)
	var v struct{ Result workspace.Validation }
	if err := json.Unmarshal([]byte(out), &v); err != nil || v.Result.OK != (exit == 0) || len(v.Result.Findings) != 1 {
		t.Fatalf("expected %s at %s, got %s", code, path, out)
	}
	f := v.Result.Findings[0]
	if f.Code != code || f.Path != path || f.Level != level || f.Message == "" || f.Suggestion == "" {
		t.Fatal(f)
	}
}

func TestCheckGuides(t *testing.T) {
	for _, tc := range []struct{ path, body, code string }{
		{"AGENTS.md", "", "guide.empty"},
		{"task/first-review/AGENTS.md", " \t\n\u3000", "guide.empty"},
		{"archive/past/AGENTS.md", "\r\n", "guide.empty"},
		{"skills/research-verify/SKILL.md", "---\nname: 'other'\ndescription: Review\n---\n", "skill.name"},
	} {
		t.Run(tc.path, func(t *testing.T) {
			root := exampleTree(t)
			t.Chdir(filepath.Join(root, "team"))
			if strings.HasPrefix(tc.path, "archive/") {
				invokeWK(t, 0, "task", "new", "past")
				invokeWK(t, 0, "task", "archive", "past")
			}
			original := fixtureText(t, tc.path)
			writeFixture(t, tc.path, tc.body)
			before := snapshot(t, root)
			for _, lang := range []string{"en", "zh"} {
				expectFinding(t, "warning", tc.code, tc.path, "--lang", lang)
			}
			if tc.code == "skill.name" {
				hits := result[[]workspace.Capability](t, "find", "--kind", "skill")
				if len(hits) != 1 || hits[0].ID != "research-verify" || hits[0].Description != "Review" {
					t.Fatal(hits)
				}
			}
			if !maps.Equal(before, snapshot(t, root)) {
				t.Fatal("check changed files")
			}
			writeFixture(t, tc.path, original)
			if got := result[workspace.Validation](t, "check"); len(got.Findings) != 0 {
				t.Fatal(got)
			}
		})
	}
}

func TestLocalBoundary(t *testing.T) {
	t.Run("file", func(t *testing.T) {
		t.Chdir(t.TempDir())
		invokeWK(t, 0, "workspace", "init")
		writeFixture(t, "local", "private")
		expectFinding(t, "error", "structure.invalid", "local")
		writeFixture(t, "workspace-kit.local.json", `{"exclude":["local"]}`)
		if v := result[workspace.Validation](t, "check"); len(v.Findings) != 0 || fixtureText(t, "local") != "private" {
			t.Fatal(v)
		}
	})
	for _, mode := range []string{"outside", "excluded"} {
		t.Run(mode, func(t *testing.T) {
			dir := t.TempDir()
			t.Chdir(dir)
			invokeWK(t, 0, "workspace", "init")
			if mode == "excluded" {
				gitAt(t, dir, "init", "-q")
				writeFixture(t, "workspace-kit.local.json", `{"exclude":[".git"]}`)
			}
			if got := result[workspace.Validation](t, "check"); len(got.Findings) != 0 {
				t.Fatal(got)
			}
			expectFinding(t, "warning", "local.skipped", ".git", "--git")
		})
	}
}
