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
			if len(all) != 2 || all[0].ID != "research-verify" || all[0].Domain != "research" || all[0].Path != "skills/research-verify/SKILL.md" || all[1].ID != "common-ratio" || all[1].Domain != "" || all[1].Path != "tools/common-ratio/AGENTS.md" {
				t.Fatal(all)
			}
			view := result[workspace.View](t)
			if !slices.Contains(view.Commands, "wk find") || !slices.Equal(view.Capabilities, all) {
				t.Fatal(view)
			}
			for i, keyword := range map[string][]string{"team": {"分母", "人群"}, "team-en": {"SURVEY", "percentage with"}}[team] {
				got := result[[]workspace.Capability](t, "find", keyword, "--kind", all[i].Kind)
				if !slices.Equal(got, all[i:i+1]) {
					t.Fatal(keyword, got)
				}
			}
			if got := result[[]workspace.Capability](t, "find", "research", "--kind", "tool"); got == nil || len(got) != 0 {
				t.Fatal(got)
			}
			out, _ := invokeWK(t, 0, "find", "--kind", "tool")
			if !strings.Contains(out, all[1].Path) || strings.Contains(out, "SKILL.md") {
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
	writeFixture(t, "domains/order/AGENTS.md", "Order")
	writeFixture(t, "tools/order-detail/AGENTS.md", "# Details\n\nRead orders.")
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
	if err := json.Unmarshal([]byte(raw), &found); err != nil || !found.Incomplete || len(found.Warnings) != 3 || len(found.Result) != 1 || found.Result[0].ID != "order-detail" {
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
	invokeWK(t, 0, "check")
	if items := result[[]workspace.Capability](t, "find"); len(items) != 4 {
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
