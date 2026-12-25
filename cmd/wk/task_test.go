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

func result[T any](t *testing.T, args ...string) T {
	t.Helper()
	s, _ := invokeWK(t, 0, append(args, "--json")...)
	var data struct {
		SchemaVersion int
		Version       string
		Result        T
	}
	if err := json.Unmarshal([]byte(s), &data); err != nil || data.SchemaVersion != 2 || data.Version == "" || data.Version != testVersion() {
		t.Fatalf("%s %v", s, err)
	}
	return data.Result
}
func TestFreshStartAndLifecycle(t *testing.T) {
	dir := t.TempDir()
	t.Chdir(dir)
	invokeWK(t, 1)
	writeFixture(t, "AGENTS.md", "keep")
	result[workspace.View](t, "workspace", "init", "--name", "Group")
	if fixtureText(t, "AGENTS.md") != "keep" {
		t.Fatal("existing guide changed")
	}
	rejectUnchanged(t, dir, "workspace", "init", "--id", "other")
	result[workspace.Task](t, "task", "new", "root", "--kind", "dev")
	result[workspace.Task](t, "task", "new", "child", "--kind", "research", "--parent", "root")
	invokeWK(t, 1, "task", "show")
	cards := result[[]workspace.Task](t, "task", "list", "--parent", "root", "--kind", "research")
	if len(cards) != 1 || cards[0].Path != "task/child/TASK.md" {
		t.Fatal(cards)
	}
	invokeWK(t, 1, "task", "update", "root", "--parent", "child")
	t.Chdir(filepath.Join(dir, "task/child/docs"))
	v := result[workspace.View](t)
	if v.Task.ID != "child" || v.Task.ParentID != "root" || v.Revision == "" {
		t.Fatal(v)
	}
	d := result[workspace.Detail](t, "task", "update", "--status", "active", "--next", "Follow up", "--dry-run")
	if !strings.Contains(d.Body, "Follow up") || result[workspace.View](t).Revision != v.Revision {
		t.Fatal(d)
	}
	result[workspace.Detail](t, "task", "update", "--status", "active", "--next", "Follow up", "--if-match", v.Revision)
	if fixtureText(t, "../TASK.md") != d.Body || d.Revision != v.Revision {
		t.Fatal("preview mismatch")
	}
	rejectUnchanged(t, dir, "task", "update", "--status", "done", "--if-match", v.Revision)
	summary := result[workspace.Detail](t, "task", "show", "--handoff")
	if summary.Task.Next != "Follow up" || summary.Body != "" || len(summary.Handoff) == 0 {
		t.Fatal(summary)
	}
	t.Chdir(dir)
	// Carry an actual deliverable from review to a read-only archive and back.
	const evidence = "task/root/docs/result.md"
	writeFixture(t, evidence, "verified build 42")
	card := fixtureText(t, "task/root/TASK.md") + "\n[Evidence](docs/result.md)\n"
	writeFixture(t, "task/root/TASK.md", card)
	hand := result[workspace.Detail](t, "task", "show", "root", "--handoff")
	invokeWK(t, 0, "task", "update", "root", "--status", "done", "--next", "", "--if-match", hand.Revision)
	before := snapshot(t, "task/root")
	result[workspace.Task](t, "task", "archive", "root")
	rejectUnchanged(t, dir, "task", "new", "root")
	rejectUnchanged(t, dir, "task", "update", "root", "--status", "active")
	archived := result[workspace.Detail](t, "task", "show", "root", "--archived")
	if !archived.Task.Archived || archived.Task.Status != "done" || !strings.Contains(archived.Body, "docs/result.md") || fixtureText(t, "archive/root/docs/result.md") != "verified build 42" {
		t.Fatal("archive lost status or evidence")
	}
	result[workspace.Detail](t, "task", "update", "child", "--next", "Continue independently")
	result[workspace.Validation](t, "check")
	if list := result[[]workspace.Task](t, "task", "list", "--archived"); len(list) != 1 || list[0].ID != "root" {
		t.Fatal(list)
	}
	result[workspace.Task](t, "task", "restore", "root")
	if !maps.Equal(before, snapshot(t, "task/root")) {
		t.Fatal("archive roundtrip changed data")
	}
	invokeWK(t, 0, "task", "update", "root", "--status", "active", "--if-match", archived.Revision)
	result[workspace.Validation](t, "check")
}
func TestDiscoveryCLI(t *testing.T) {
	dir := t.TempDir()
	t.Chdir(dir)
	invokeWK(t, 0, "workspace", "init")
	for _, arg := range []string{"prime", "inspect", "subtask", "skill", "workflow", "init"} {
		invokeWK(t, 2, arg)
	}
	if len(result[[]workspace.Template](t, "task", "templates")) != 4 {
		t.Fatal("templates")
	}
	if result[string](t, "version") != testVersion() {
		t.Fatal("version mismatch")
	}
	for kind, dirs := range map[string][]string{"general": {}, "dev": {"docs", "local", "repos", "test"}, "debug": {"docs", "local", "test"}, "research": {"docs", "local", "output"}} {
		invokeWK(t, 0, "task", "new", kind, "--kind", kind)
		entries, err := os.ReadDir(filepath.Join("task", kind))
		if err != nil {
			t.Fatal(err)
		}
		var names []string
		for _, e := range entries {
			names = append(names, e.Name())
		}
		if !slices.Equal(names, append([]string{"AGENTS.md", "TASK.md"}, dirs...)) {
			t.Fatal(kind, names)
		}
	}
	template := result[workspace.Template](t, "task", "templates", "debug")
	if len(template.Dirs) != 3 || template.Card == "" {
		t.Fatal(template)
	}
	result[map[string]string](t, "repo", "add", "editor", "org/editor")
	result[workspace.Task](t, "task", "new", "work", "--repos", "editor")
	if got := result[string](t, "repo", "path", "editor", "--task", "work"); filepath.Base(got) != "editor" {
		t.Fatal(got)
	}
	invokeWK(t, 1, "repo", "remove", "editor")
	if err := os.Remove(filepath.Join(dir, "task/work/AGENTS.md")); err != nil {
		t.Fatal(err)
	}
	out, _ := invokeWK(t, 1, "check", "--json")
	if !strings.Contains(out, "task/work/AGENTS.md") {
		t.Fatal(out)
	}
}

func TestExampleScopes(t *testing.T) {
	examples := exampleTree(t)
	for _, name := range []string{"team", "team-en"} {
		root := filepath.Join(examples, name)
		for dir, scope := range map[string]string{".": "workspace", "task": "tasks", "task/first-review/docs": "task", "task/welcome": "task", "domains/research": "domain"} {
			t.Chdir(filepath.Join(root, dir))
			v := result[workspace.View](t)
			if v.Scope != scope {
				t.Fatal(dir, v)
			}
			raw, _ := json.Marshal(v)
			if dir == "task/welcome" && strings.Contains(string(raw), "first-review") {
				t.Fatal("sibling leaked")
			}
			if dir == "task/first-review/docs" && (v.Current == "" || !strings.Contains(string(raw), "domains/research/AGENTS.md") || strings.Contains(string(raw), "75%")) {
				t.Fatal("unexpected disclosure", v)
			}
			if scope != "task" && v.Task != nil {
				t.Fatal(dir, v)
			}
		}
	}
}

func TestTaskStartupAndMissingCopies(t *testing.T) {
	dir := t.TempDir()
	t.Chdir(dir)
	invokeWK(t, 0, "workspace", "init", "--id", "studio", "--lang", "zh")
	invokeWK(t, 0, "repo", "add", "web", "team/web")
	invokeWK(t, 1, "task", "new", "bad", "--task-copies", "web")
	invokeWK(t, 0, "task", "new", "draft", "--repos", "web", "--lang", "zh")
	invokeWK(t, 0, "task", "update", "draft", "--task-copies", "web")
	t.Chdir(filepath.Join(dir, "task/draft"))
	card, err := os.ReadFile("TASK.md")
	if err != nil {
		t.Fatal(err)
	}
	body := strings.NewReplacer("## 目标", "## 目标\n查明失败原因", "## 范围与授权", "## 范围与授权\n仅调研，不得改代码。").Replace(string(card))
	if err := os.WriteFile("TASK.md", []byte(body), 0644); err != nil {
		t.Fatal(err)
	}
	for _, args := range [][]string{nil, {"task", "show", "--handoff"}} {
		out, _ := invokeWK(t, 0, append(args, "--json")...)
		for _, s := range []string{"查明失败原因", "仅调研，不得改代码。", `"workspaceId":"studio"`, `"taskCopies":["web"]`} {
			if !strings.Contains(out, s) {
				t.Fatal(out)
			}
		}
	}
	invokeWK(t, 1, "repo", "path", "web")
	invokeWK(t, 1, "repo", "path", "web", "--root", dir)
	repos := result[[]workspace.Repository](t, "repo", "status")
	if len(repos) != 1 || !repos[0].TaskCopy || repos[0].State != "unavailable" || repos[0].Branch != "" {
		t.Fatal(repos)
	}
	invokeWK(t, 1, "check", "--git")
	invokeWK(t, 0, "task", "update", "--task-copies", "")
	if got := result[string](t, "repo", "path", "web"); got != filepath.Join(dir, "repos/web") {
		t.Fatal(got)
	}
}
func TestPartialSearch(t *testing.T) {
	dir := t.TempDir()
	t.Chdir(dir)
	invokeWK(t, 0, "workspace", "init")
	invokeWK(t, 0, "repo", "add", "web", "team/web")
	for _, id := range []string{"valid", "broken"} {
		invokeWK(t, 0, "task", "new", id)
	}
	if err := os.WriteFile("task/broken/TASK.md", []byte("# Broken\n"), 0644); err != nil {
		t.Fatal(err)
	}
	out, _ := invokeWK(t, 0, "task", "list", "--query", "valid", "--json")
	for _, s := range []string{`"incomplete":true`, `"validCount":1`, `"invalidCount":1`, "task/broken/TASK.md", `"id":"valid"`} {
		if !strings.Contains(out, s) {
			t.Fatal(out)
		}
	}
	empty, _ := invokeWK(t, 0, "task", "list", "--query", "zero", "--json")
	var listing struct {
		Incomplete               bool
		ValidCount, InvalidCount int
		Result                   []workspace.Task
		Warnings                 []string
	}
	if err := json.Unmarshal([]byte(empty), &listing); err != nil || !listing.Incomplete || listing.ValidCount != 1 || listing.InvalidCount != 1 || len(listing.Result) != 0 || len(listing.Warnings) == 0 {
		t.Fatal(empty, err)
	}
	invokeWK(t, 1, "check")
	invokeWK(t, 1, "repo", "remove", "web")
	invokeWK(t, 0, "task", "new", "another")
	for _, args := range [][]string{{"task", "list", "--json"}, {"task", "list", "--json", "--query", "valid"}} {
		raw, _ := invokeWK(t, 0, args...)
		if !strings.Contains(raw, `"validCount":2`) || !strings.Contains(raw, `"invalidCount":1`) || !strings.Contains(raw, `"warnings":[`) || strings.Contains(raw, `"id":"another"`) != (len(args) == 3) {
			t.Fatal(raw)
		}
	}
}

func TestOrganizationHandoff(t *testing.T) {
	base := filepath.Join(exampleTree(t), "organization")
	company := filepath.Join(base, "company-root")
	t.Chdir(filepath.Join(company, "task/check-title"))
	request := result[workspace.View](t)
	if request.Task.ParentID != "preview" || !strings.Contains(request.Authorization, "不改稿") {
		t.Fatal(request)
	}
	var content string
	for _, l := range result[[]workspace.LinkedWorkspace](t, "workspace", "list") {
		if l.ID == "orchard-content" && l.State == "verified" {
			content = l.Path
		}
	}
	if content == "" {
		t.Fatal("missing content workspace")
	}
	t.Chdir(filepath.Join(content, "task/title"))
	v := result[workspace.View](t)
	if v.Task.ID != "title" || !strings.Contains(v.Current, "v2") || !strings.Contains(v.Authorization, "不得改设计稿") {
		t.Fatal(v)
	}
	links := result[[]workspace.LinkedWorkspace](t, "workspace", "list")
	if len(links) != 1 || links[0].State != "verified" || links[0].ID != "orchard-design" {
		t.Fatal(links)
	}
	design := links[0].Path
	before := snapshot(t, design)
	t.Chdir(design)
	if result[workspace.View](t).Task != nil {
		t.Fatal("inherited task")
	}
	d := result[workspace.Detail](t, "task", "show", "layout", "--handoff")
	if !strings.Contains(d.Current, "output/title.md") || d.Authorization == v.Authorization {
		t.Fatal(d)
	}
	spec := fixtureText(t, filepath.Join(filepath.Dir(d.Task.Path), "output/title.md"))
	if !strings.Contains(spec, "v2") || !strings.Contains(spec, "十个全角字") {
		t.Fatal(spec)
	}
	// Record the receipt on the receiving card. The source remains read-only.
	const receipt = "回报协调组：按 layout v2 核对标题"
	invokeWK(t, 0, "--root", content, "task", "update", "title", "--next", receipt, "--if-match", v.Revision)
	t.Chdir(company)
	got := result[workspace.Detail](t, "--root", content, "task", "show", "title", "--handoff")
	if got.Task.Next != receipt || got.Authorization != v.Authorization || !samePath(t, got.Root, content) {
		t.Fatal(got)
	}
	invokeWK(t, 0, "task", "update", "check-title", "--status", "review", "--if-match", request.Revision)
	if !maps.Equal(before, snapshot(t, design)) || result[workspace.Detail](t, "task", "show", "preview").Task.Status != "active" {
		t.Fatal("handoff changed source or parent")
	}

}

func TestInvalidInventoryEntries(t *testing.T) {
	for _, issue := range []string{"missing-card", "missing-guide", "bad-state", "duplicate", "cycle", "orphan"} {
		t.Run(issue, func(t *testing.T) {
			t.Chdir(t.TempDir())
			invokeWK(t, 0, "workspace", "init")
			invokeWK(t, 0, "repo", "add", "demo", "example/demo")
			invokeWK(t, 0, "task", "new", "valid")
			invokeWK(t, 0, "task", "new", "bad")
			const bad = "task/bad/TASK.md"
			const header = "# Bad\n- Kind: dev\n- Status: active\n"
			switch issue {
			case "missing-card":
				if err := os.Rename(bad, "backup"); err != nil {
					t.Fatal(err)
				}
			case "missing-guide":
				if err := os.Rename("task/bad/AGENTS.md", "guide"); err != nil {
					t.Fatal(err)
				}
			case "bad-state":
				writeFixture(t, bad, strings.Replace(header, "active", "unknown", 1))
			case "duplicate":
				writeFixture(t, "archive/bad/TASK.md", header)
				writeFixture(t, "archive/bad/AGENTS.md", "Guide")
			case "cycle":
				writeFixture(t, bad, header+"- Parent: bad\n")
			case "orphan":
				writeFixture(t, bad, header+"- Parent: absent\n")
			}
			out, _ := invokeWK(t, 1, "check", "--json")
			if !strings.Contains(out, "/bad/") && !strings.Contains(out, "archive/bad") {
				t.Fatal(out)
			}
			for _, filter := range [][]string{nil, {"--query", "valid"}, {"--query", "nothing"}} {
				raw, _ := invokeWK(t, 0, append([]string{"task", "list", "--json"}, filter...)...)
				var data struct {
					Incomplete               bool
					ValidCount, InvalidCount int
					Warnings                 []string
					Result                   []workspace.Task
				}
				if err := json.Unmarshal([]byte(raw), &data); err != nil {
					t.Fatal(err)
				}
				if !data.Incomplete || data.ValidCount != 1 || data.InvalidCount != 1 || len(data.Warnings) != 1 || strings.Contains(raw, `"id":"bad"`) {
					t.Fatal(raw)
				}
				if len(filter) == 0 || filter[1] == "valid" {
					if len(data.Result) != 1 || data.Result[0].ID != "valid" {
						t.Fatal(raw)
					}
				} else if len(data.Result) != 0 {
					t.Fatal(raw)
				}
			}
			before := fixtureText(t, "workspace-kit.json")
			invokeWK(t, 1, "repo", "remove", "demo")
			if fixtureText(t, "workspace-kit.json") != before {
				t.Fatal("registration changed")
			}
		})
	}
}
