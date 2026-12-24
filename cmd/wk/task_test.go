package main

import (
	"encoding/json"
	"os"
	"path/filepath"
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
	if err := json.Unmarshal([]byte(s), &data); err != nil || data.SchemaVersion != 2 || data.Version != version {
		t.Fatalf("%s %v", s, err)
	}
	return data.Result
}
func TestFreshStartAndLifecycle(t *testing.T) {
	dir := t.TempDir()
	t.Chdir(dir)
	invokeWK(t, 1)
	result[workspace.View](t, "workspace", "init", "--name", "Group")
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
	invokeWK(t, 1, "task", "update", "--status", "done", "--if-match", v.Revision)
	summary := result[workspace.Detail](t, "task", "show", "--handoff")
	if summary.Task.Next != "Follow up" || summary.Body != "" || len(summary.Handoff) == 0 {
		t.Fatal(summary)
	}
	t.Chdir(dir)
	result[workspace.Task](t, "task", "archive", "root")
	if list := result[[]workspace.Task](t, "task", "list", "--archived"); len(list) != 1 || list[0].ID != "root" {
		t.Fatal(list)
	}
	result[workspace.Task](t, "task", "restore", "root")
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
	cwd, err := os.Getwd()
	if err != nil {
		t.Fatal(err)
	}
	for _, name := range []string{"team", "team-en"} {
		root := filepath.Join(cwd, "../../examples", name)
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
