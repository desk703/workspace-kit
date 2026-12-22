package main

import (
	"bytes"
	"encoding/json"
	"os"
	"path/filepath"
	"slices"
	"strings"
	"testing"

	"github.com/desk703/workspace-kit/internal/workspace"
)

func runJSON(t *testing.T, dest any, args ...string) {
	t.Helper()
	var out, diag bytes.Buffer
	rc := run(append(args, "--json"), &out, &diag)
	if dest == nil {
		if rc == 0 || out.Len() != 0 || diag.Len() == 0 {
			t.Fatalf("expected failure for %q: %d %s %s", args, rc, out.String(), diag.String())
		}
		return
	}
	var meta struct{ SchemaVersion int }
	if rc != 0 || diag.Len() != 0 || json.Unmarshal(out.Bytes(), &meta) != nil || meta.SchemaVersion != 1 || json.Unmarshal(out.Bytes(), dest) != nil {
		t.Fatalf("%q: %d %s %s", args, rc, out.String(), diag.String())
	}
}

func TestChildLifecycle(t *testing.T) {
	root := t.TempDir()
	t.Chdir(root)
	runJSON(t, &struct{}{}, "init")
	for _, id := range []string{"a", "b", "a/other", "b/same"} {
		var d workspace.Detail
		runJSON(t, &d, "task", "new", id)
		if d.Task.ID != id || d.Task.Kind != "" {
			t.Fatal(d)
		}
	}
	var created workspace.Detail
	runJSON(t, &created, "task", "new", "a/same", "--kind", "跨平台 QA")
	if created.Task.ParentID != "a" || created.Task.Kind != "跨平台 QA" || created.Task.Path != "task/a/subtask/same/TASK.md" {
		t.Fatal(created)
	}
	runJSON(t, nil, "task", "new", "a/same")
	runJSON(t, nil, "task", "list", "--parent", "")
	var list workspace.Report
	runJSON(t, &list, "task", "list")
	if len(list.Tasks) != 2 || list.Counts["planned"] != 2 {
		t.Fatal(list)
	}

	snapshots := map[string]string{}
	for _, id := range []string{"a", "b", "a/other", "b/same"} {
		var d workspace.Detail
		runJSON(t, &d, "task", "show", id)
		snapshots[id] = d.Body
	}
	for _, name := range []string{"AGENTS.md", "task/a/AGENTS.md", created.Local + "/AGENTS.md", "task/a/subtask/same/NEXT.md"} {
		if err := os.WriteFile(name, []byte("private contents"), 0644); err != nil {
			t.Fatal(err)
		}
	}
	t.Chdir(created.Local)
	var prime struct {
		workspace.Report
		Context workspace.Context
	}
	runJSON(t, &prime, "prime")
	c := prime.Context
	if c.State != "resolved" || c.Task == nil || *c.Task != created.Task || c.Local != created.Local || c.ParentPath != "task/a/TASK.md" ||
		c.Resume != "task/a/subtask/same/NEXT.md" || !slices.Equal(c.Rules, []string{"AGENTS.md", "task/a/AGENTS.md", created.Local + "/AGENTS.md"}) || prime.Counts["planned"] != 2 {
		t.Fatal(c, prime.Report)
	}
	var handoff workspace.Detail
	runJSON(t, &handoff, "task", "prime", "--handoff")
	if handoff.Task != created.Task || handoff.Revision == "" || handoff.Revision != c.Revision || len(handoff.Handoff) == 0 || handoff.ParentPath != c.ParentPath || handoff.Body != "" {
		t.Fatal(handoff)
	}
	runJSON(t, nil, "task", "update", "", "--status", "done")
	args := []string{"task", "update", "--status", "active", "--next", "对比", "--owner", "A", "--if-match", c.Revision}
	var preview, updated, shown workspace.Detail
	runJSON(t, nil, args...)
	runJSON(t, &preview, append(args, "--dry-run")...)
	runJSON(t, &updated, append(args, "--add-fields")...)
	runJSON(t, nil, append(args, "--add-fields")...)
	runJSON(t, &shown, "task", "show")
	if preview.Revision != c.Revision || updated.Revision == c.Revision || updated.Task != shown.Task || preview.Body != shown.Body ||
		shown.Task.ID != "a/same" || shown.Task.Kind != "跨平台 QA" || shown.Task.Status != "active" || shown.Task.Next != "对比" || shown.Task.Owner != "A" {
		t.Fatal(preview, updated, shown)
	}
	var children workspace.Report
	runJSON(t, &children, "task", "list", "--parent", "a", "--kind", "跨平台 QA", "--status", "active", "--query", "SAME")
	if children.ParentID != "a" || !slices.Equal(children.Tasks, []workspace.Task{shown.Task}) || children.Counts["planned"] != 1 || children.Counts["active"] != 1 {
		t.Fatal(children)
	}
	if err := os.Mkdir("repo", 0755); err != nil {
		t.Fatal(err)
	}
	if err := os.WriteFile("repo/.git", []byte("gitdir: ignored"), 0644); err != nil {
		t.Fatal(err)
	}
	t.Chdir("repo")
	var nested struct{ Context workspace.Context }
	runJSON(t, &nested, "prime")
	if nested.Context.State != "none" || nested.Context.Task != nil {
		t.Fatal(nested)
	}
	runJSON(t, nil, "task", "update", "--status", "done")
	runJSON(t, nil, "task", "update", "--root", root, "--status", "done")
	var done workspace.Detail
	runJSON(t, &done, "task", "update", "a/same", "--root", root, "--status", "done", "--if-match", shown.Revision)
	if done.Task.ID != "a/same" || done.Task.Status != "done" {
		t.Fatal(done)
	}
	for id, body := range snapshots {
		var d workspace.Detail
		runJSON(t, &d, "task", "show", id, "--root", root)
		if d.Body != body {
			t.Fatalf("modified %s", id)
		}
	}
}

func TestNoImplicitFallback(t *testing.T) {
	root := t.TempDir()
	t.Chdir(root)
	runJSON(t, &struct{}{}, "init")
	for _, id := range []string{"p", "p/c"} {
		runJSON(t, &struct{}{}, "task", "new", id)
	}
	for _, rel := range []string{"subtask", "subtask/missing/local", "subtask/c/subtask/d", "subtask/c/local/subtask/d", "local/unexpected"} {
		t.Run(rel, func(t *testing.T) {
			dir := filepath.Join(root, "task", "p", rel)
			if err := os.MkdirAll(dir, 0755); err != nil {
				t.Fatal(err)
			}
			if strings.HasSuffix(rel, "unexpected") {
				if err := os.WriteFile(filepath.Join(dir, "TASK.md"), []byte("- Status: planned"), 0644); err != nil {
					t.Fatal(err)
				}
			}
			t.Chdir(dir)
			var p struct{ Context workspace.Context }
			runJSON(t, &p, "prime")
			if p.Context.State != "unresolved" || p.Context.Task != nil || p.Context.Reason == "" {
				t.Fatal(p)
			}
			runJSON(t, nil, "task", "show")
			runJSON(t, nil, "task", "update", "--status", "done")
		})
	}
	for _, id := range []string{"p", "p/c"} {
		var d workspace.Detail
		runJSON(t, &d, "task", "show", id)
		if d.Task.Status != "planned" {
			t.Fatal(d)
		}
	}
}
