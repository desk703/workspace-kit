package main

import (
	"os"
	"os/exec"
	"path/filepath"
	"strings"
	"testing"

	"github.com/desk703/workspace-kit/internal/workspace"
)

func gitAt(t *testing.T, dir string, args ...string) string {
	t.Helper()
	cmd := exec.Command("git", append([]string{"-c", "user.name=Fixture", "-c", "user.email=fixture@example.invalid", "-c", "commit.gpgsign=false"}, args...)...)
	cmd.Dir = dir
	for _, item := range os.Environ() {
		if !strings.HasPrefix(strings.ToUpper(item), "GIT_") {
			cmd.Env = append(cmd.Env, item)
		}
	}
	cmd.Env = append(cmd.Env, "GIT_CONFIG_NOSYSTEM=1", "GIT_CONFIG_GLOBAL="+os.DevNull, "GIT_ALLOW_PROTOCOL=file")
	data, err := cmd.CombinedOutput()
	if err != nil {
		t.Fatalf("git %v: %v %s", args, err, data)
	}
	return string(data)
}

func writeFixture(t *testing.T, name, body string) {
	t.Helper()
	if err := os.MkdirAll(filepath.Dir(name), 0755); err != nil {
		t.Fatal(err)
	}
	if err := os.WriteFile(name, []byte(body), 0644); err != nil {
		t.Fatal(err)
	}
}
func fixtureText(t *testing.T, name string) string {
	t.Helper()
	data, err := os.ReadFile(name)
	if err != nil {
		t.Fatal(err)
	}
	return string(data)
}

func gitWorkspace(t *testing.T) (string, string) {
	t.Helper()
	base := t.TempDir()
	dir := filepath.Join(base, "studio")
	main := filepath.Join(dir, "repos/app")
	writeFixture(t, filepath.Join(main, "tracked"), "original\n")
	t.Chdir(dir)
	invokeWK(t, 0, "workspace", "init", "--lang", "en")
	gitAt(t, main, "init", "-q", "-b", "main")
	gitAt(t, main, "remote", "add", "origin", "https://example.invalid/studio/app.git")
	gitAt(t, main, "add", "tracked")
	gitAt(t, main, "commit", "-qm", "base")
	invokeWK(t, 0, "repo", "add", "app", "studio/app")
	invokeWK(t, 0, "task", "new", "demo", "--kind", "dev", "--lang", "en")
	return base, main
}

func TestPreserveExternalGitWorktree(t *testing.T) {
	for _, tc := range []struct {
		action, name string
		separate     bool
	}{
		{"archive", "local/base.git", false}, {"restore", "local/data", false},
		{"archive", "docs/.hidden/storage", false}, {"restore", "local/metadata", true},
	} {
		t.Run(tc.action+"/"+tc.name, func(t *testing.T) {
			base, main := gitWorkspace(t)
			src, dst := "task/demo", "archive/demo"
			if tc.action == "restore" {
				invokeWK(t, 0, "task", "archive", "demo")
				src, dst = dst, src
			}
			store := filepath.Join(base, "studio", src, tc.name)
			external := filepath.Join(base, "external")
			if tc.separate {
				gitAt(t, main, "clone", "-q", "--separate-git-dir", store, main, external)
			} else {
				gitAt(t, main, "clone", "-q", "--bare", main, store)
				gitAt(t, store, "worktree", "add", "-qb", "topic", external)
			}
			writeFixture(t, filepath.Join(external, "tracked"), "local edits\n")
			card := fixtureText(t, src+"/TASK.md")
			registration := gitAt(t, external, "worktree", "list", "--porcelain")
			status := gitAt(t, external, "status", "--porcelain")
			if !strings.Contains(status, "M tracked") {
				t.Fatal(status)
			}
			for _, lang := range []string{"en", "zh"} {
				_, diagnostic := invokeWK(t, 1, "task", tc.action, "demo", "--lang", lang)
				if !strings.Contains(diagnostic, "Git") {
					t.Fatal(diagnostic)
				}
			}
			if _, err := os.Lstat(dst); !os.IsNotExist(err) {
				t.Fatalf("destination exists: %v", err)
			}
			if fixtureText(t, src+"/TASK.md") != card || fixtureText(t, filepath.Join(external, "tracked")) != "local edits\n" ||
				gitAt(t, external, "status", "--porcelain") != status || gitAt(t, external, "worktree", "list", "--porcelain") != registration {
				t.Fatal("task, external edits or Git registration changed")
			}
		})
	}
}

func TestMoveOrdinaryMaterial(t *testing.T) {
	t.Chdir(t.TempDir())
	invokeWK(t, 0, "workspace", "init")
	invokeWK(t, 0, "task", "new", "demo")
	for _, file := range []string{"HEAD", "config", "objects/example", "readme.git", "example.git/refs/item"} {
		writeFixture(t, "task/demo/docs/"+file, "report")
	}
	invokeWK(t, 0, "task", "archive", "demo")
	invokeWK(t, 0, "task", "restore", "demo")
	if fixtureText(t, "task/demo/docs/HEAD") != "report" {
		t.Fatal("lost report")
	}
}

func samePath(t *testing.T, got, want string) bool {
	t.Helper()
	a, err := os.Stat(got)
	if err != nil {
		t.Fatal(err)
	}
	b, err := os.Stat(want)
	if err != nil {
		t.Fatal(err)
	}
	return os.SameFile(a, b)
}

func TestCheckoutLifecycleFromDocs(t *testing.T) {
	base, main := gitWorkspace(t)
	dir := filepath.Join(base, "studio")
	copyDir := filepath.Join(dir, "task/demo/repos/app")
	invokeWK(t, 0, "task", "new", "child", "--parent", "demo")
	invokeWK(t, 0, "task", "update", "demo", "--repos", "app", "--task-copies", "app", "--status", "active")
	t.Chdir(filepath.Join(dir, "task/demo/docs"))
	if gitAt(t, main, "status", "--porcelain") != "" {
		t.Fatal("expected clean primary")
	}
	check := func(state, branch string) {
		t.Helper()
		r := result[[]workspace.Repository](t, "repo", "status", "app")
		if len(r) != 1 || r[0].State != state || r[0].Branch != branch {
			t.Fatal(r)
		}
		if state == "modified" && (!r[0].TaskCopy || !samePath(t, r[0].Path, copyDir)) {
			t.Fatal(r)
		}
	}
	check("unavailable", "")
	v := result[workspace.View](t, "--lang", "en")
	if len(v.Repos) != 1 || !strings.Contains(v.Repos[0].Warning, "missing") {
		t.Fatal(v)
	}
	invokeWK(t, 1, "repo", "path", "app")
	invokeWK(t, 1, "check", "--git")
	gitAt(t, main, "worktree", "add", "-qb", "feature", copyDir)
	writeFixture(t, filepath.Join(copyDir, "tracked"), "draft\n")
	check("modified", "feature")
	invokeWK(t, 0, "task", "update", "--task-copies", "")
	check("unavailable", "")
	invokeWK(t, 1, "repo", "path", "app")
	t.Chdir(dir)
	invokeWK(t, 1, "task", "archive", "demo")
	if fixtureText(t, filepath.Join(copyDir, "tracked")) != "draft\n" {
		t.Fatal("lost edits")
	}
	moved := filepath.Join(base, "finished")
	gitAt(t, main, "worktree", "move", copyDir, moved)
	before := gitAt(t, main, "worktree", "list", "--porcelain")
	card := fixtureText(t, "task/demo/TASK.md")
	for _, action := range []string{"archive", "restore"} {
		task := result[workspace.Task](t, "task", action, "demo")
		if task.Status != "active" || fixtureText(t, task.Path) != card || result[workspace.Detail](t, "task", "show", "child").Task.ParentID != "demo" {
			t.Fatal(task)
		}
		if gitAt(t, main, "worktree", "list", "--porcelain") != before || !strings.Contains(gitAt(t, moved, "status", "--porcelain"), "M tracked") || fixtureText(t, filepath.Join(moved, "tracked")) != "draft\n" {
			t.Fatal("external worktree changed")
		}
		invokeWK(t, 0, "check", "--git")
	}
}

func TestArchiveBoundaries(t *testing.T) {
	for _, material := range []string{"nested-workspace", "symlink"} {
		t.Run(material, func(t *testing.T) {
			root := exampleTree(t)
			t.Chdir(filepath.Join(root, "team"))
			const target = "task/first-review/docs/other"
			if material == "symlink" {
				if err := os.Symlink("draft.md", target); err != nil {
					t.Skip(err)
				}
			} else {
				writeFixture(t, filepath.Join(target, "workspace-kit.json"), `{"schemaVersion":2,"id":"inner","name":"Inner"}`)
			}
			rejectUnchanged(t, root, "task", "archive", "first-review")
		})
	}
}

// Both worktrees have the same origin. Only the task can select the right one.
func TestParallelTaskWorktrees(t *testing.T) {
	app := filepath.Join(exampleTree(t), "organization/app-workspace")
	repo := filepath.Join(app, "repos/client")
	writeFixture(t, filepath.Join(repo, "tracked"), "base")
	gitAt(t, repo, "init", "-q", "-b", "main")
	gitAt(t, repo, "remote", "add", "origin", "https://example.invalid/orchard/client.git")
	gitAt(t, repo, "add", "tracked")
	gitAt(t, repo, "commit", "-qm", "base")
	ids := []string{"resize", "contrast"}
	heads := map[string]string{}
	for _, id := range ids {
		tree := filepath.Join(app, "task", id, "repos/client")
		gitAt(t, repo, "worktree", "add", "-qb", id, tree, "HEAD")
		gitAt(t, tree, "commit", "--allow-empty", "-qm", id)
		heads[id] = strings.TrimSpace(gitAt(t, tree, "rev-parse", "HEAD"))
		writeFixture(t, filepath.Join(tree, "tracked"), id)
	}
	t.Chdir(app)
	invokeWK(t, 0, "check", "--git")
	for _, id := range ids {
		task := filepath.Join(app, "task", id)
		tree := filepath.Join(task, "repos/client")
		t.Chdir(task)
		path := result[string](t, "repo", "path", "client")
		rows := result[[]workspace.Repository](t, "repo", "status")
		if !samePath(t, path, tree) || len(rows) != 1 || !rows[0].TaskCopy || rows[0].Commit != heads[id] || rows[0].Branch != id || rows[0].State != "modified" {
			t.Fatal(id, path, rows)
		}
		if fixtureText(t, filepath.Join(path, "tracked")) != id {
			t.Fatal("different task's draft")
		}
	}
	// Losing one checkout must not select the other task or the main branch.
	t.Chdir(app)
	gitAt(t, repo, "worktree", "move", filepath.Join(app, "task/resize/repos/client"), filepath.Join(app, "parked"))
	invokeWK(t, 1, "repo", "path", "client", "--task", "resize")
	path := result[string](t, "repo", "path", "client", "--task", "contrast")
	if fixtureText(t, filepath.Join(path, "tracked")) != "contrast" || fixtureText(t, "parked/tracked") != "resize" || gitAt(t, repo, "status", "--porcelain") != "" {
		t.Fatal("worktree isolation lost")
	}
}
