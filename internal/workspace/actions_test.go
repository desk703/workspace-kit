package workspace

import (
	"os"
	"os/exec"
	"path/filepath"
	"strings"
	"sync"
	"testing"
)

func TestTaskUpdatePreservesBody(t *testing.T) {
	dir := t.TempDir()
	w := openTemp(t, dir)
	before := "\uFEFF# 样例\r\n- 类型：dev\r\n- 当前状态：计划中\r\n- 下一步：\r\n"
	body := "## 本轮工作\r\n原始 A，排除 B。[参考](../other/TASK.md)\r\n## 历史\r\n- 当前状态：已完成\r\n不要恢复旧候选"
	put(t, dir, "task/one/TASK.md", before+body)

	initial, err := w.Detail("one", false, true)
	if err != nil || len(initial.Handoff) == 0 || len(initial.Related) != 1 || !strings.Contains(initial.Current, "排除 B") || strings.Contains(initial.Current, "旧候选") {
		t.Fatal(initial, err)
	}
	status, next := "review", "确认原视角"
	change := Change{Status: &status, Next: &next, IfMatch: initial.Revision}
	updated, err := w.Update("one", change)
	if err != nil || updated.Task.Status != "review" || updated.Task.Next != next || updated.Revision == initial.Revision {
		t.Fatal(updated, err)
	}
	if _, err = w.Update("one", change); err == nil {
		t.Fatal("stale revision accepted")
	}
	want := strings.Replace(strings.Replace(before, "计划中", "待评审", 1), "下一步：", "下一步："+next, 1) + body
	raw, err := w.Detail("one", true, false)
	if err != nil || raw.Body != want {
		t.Fatalf("%q != %q (%v)", raw.Body, want, err)
	}
}

func TestConcurrentTaskUpdates(t *testing.T) {
	id := "a"
	t.Run(id, func(t *testing.T) {
		dir := t.TempDir()
		w := openTemp(t, dir)
		if _, err := w.NewTask("a", "general", Change{}); err != nil {
			t.Fatal(err)
		}
		d, err := w.Detail(id, false, false)
		if err != nil {
			t.Fatal(err)
		}
		var wg sync.WaitGroup
		successes := make(chan bool, 8)
		for i := 0; i < 8; i++ {
			wg.Add(1)
			go func() {
				defer wg.Done()
				status := "blocked"
				if _, err := w.Update(id, Change{Status: &status, IfMatch: d.Revision}); err == nil {
					successes <- true
				}
			}()
		}
		wg.Wait()
		if len(successes) != 1 {
			t.Fatal(len(successes))
		}
		if _, err := os.Stat(filepath.Join(dir, filepath.Dir(d.Task.Path), ".wk-update.lock")); !os.IsNotExist(err) {
			t.Fatal("lock left behind")
		}
	})
}

func TestRepositoryMapping(t *testing.T) {
	dir := t.TempDir()
	put(t, dir, configFile, `{"schemaVersion":2,"id":"test","name":"team","repositories":{"demo":"org/demo"}}`)
	put(t, dir, localFile, `{"repositories":{"demo":"other/本地 工作区"}}`)
	w := openTemp(t, dir)
	repos, err := w.Repos("demo", true)
	if err != nil || len(repos) != 1 || !repos[0].Mapped || repos[0].State != "unavailable" {
		t.Fatal(repos, err)
	}
	wd := repos[0].Path
	if err := os.MkdirAll(wd, 0755); err != nil {
		t.Fatal(err)
	}
	git := func(args ...string) {
		cmd := exec.Command("git", args...)
		cmd.Dir = wd
		if out, err := cmd.CombinedOutput(); err != nil {
			t.Fatalf("%v %s", err, out)
		}
	}
	git("init", "-q")
	git("remote", "add", "origin", "https://example.invalid/org/wrong.git")
	if r, _ := w.Repos("demo", true); r[0].Warning == "" {
		t.Fatal(r)
	}
	git("remote", "set-url", "origin", "https://example.invalid/org/demo.git")
	git("-c", "user.name=Fixture", "-c", "user.email=fixture@example.invalid", "-c", "commit.gpgsign=false", "commit", "--allow-empty", "-m", "初始样例")
	git("checkout", "--detach")
	if r, _ := w.Repos("demo", true); r[0].State != "clean" || r[0].Branch != "(detached)" {
		t.Fatal(r)
	}
	put(t, wd, "file.txt", "edit")
	if r, _ := w.Repos("demo", true); r[0].State != "modified" {
		t.Fatal(r)
	}
	if _, err := w.Repos("other", false); err == nil {
		t.Fatal("unknown repo")
	}
}

func TestHandoffDoesNotAdoptTemplateHintsOrHistoricalDecisions(t *testing.T) {
	dir := t.TempDir()
	put(t, dir, "task/demo/TASK.md", "# Demo\n- Kind: general\n- Status: review\n## 本轮工作\n<!-- candidate pending -->\n## History\nApproved A\n[peer](../peer/TASK.md)")
	d, err := openTemp(t, dir).Detail("demo", false, true)
	if err != nil || d.Current != "" || len(d.Warnings) < 2 || len(d.Related) != 1 || strings.Contains(d.Header, "Approved A") {
		t.Fatal(d, err)
	}
}

func TestTwoWorktreesAndGitValidation(t *testing.T) {
	dir := t.TempDir()
	w := openTemp(t, dir)
	must(t, w.Register("demo", "example/demo", false))
	if !w.Check().OK || w.Validate(true).OK {
		t.Fatal("missing Git checkout should only fail explicit verification")
	}
	main := filepath.Join(dir, "repos", "demo")
	must(t, os.MkdirAll(main, 0755))
	git := func(args ...string) {
		cmd := exec.Command("git", args...)
		cmd.Dir = main
		if b, err := cmd.CombinedOutput(); err != nil {
			t.Fatalf("git %v: %v %s", args, err, b)
		}
	}
	git("init", "-q")
	git("remote", "add", "origin", "https://example.invalid/example/demo.git")
	git("-c", "user.name=Fixture", "-c", "user.email=fixture@example.invalid", "-c", "commit.gpgsign=false", "commit", "--allow-empty", "-m", "test")
	for _, id := range []string{"draft", "review"} {
		makeTask(t, w, id, "dev", Change{Repos: str("demo"), TaskCopies: str("demo")})
		git("worktree", "add", "-b", id, filepath.Join(dir, "task", id, "repos", "demo"))
	}
	put(t, dir, "task/draft/repos/demo/note", "draft only")
	for _, id := range []string{"draft", "review"} {
		repos, err := w.Checkouts("demo", id, true)
		must(t, err)
		r := repos[0]
		if r.Branch != id || r.Commit == "" || !r.TaskCopy || (r.State == "modified") != (id == "draft") {
			t.Fatalf("%+v", r)
		}
	}
	if v := w.Validate(true); !v.OK {
		t.Fatal(v)
	}
	// The primary is clean. Neither a missing task copy nor a copied .git
	// pointer may turn into a successful primary or peer status.
	makeTask(t, w, "missing", "dev", Change{Repos: str("demo"), TaskCopies: str("demo")})
	missing, err := w.Checkouts("demo", "missing", true)
	must(t, err)
	if missing[0].State != "unavailable" || missing[0].Branch != "" || w.Validate(true).OK {
		t.Fatal(missing)
	}
	raw, err := os.ReadFile(filepath.Join(dir, "task/review/repos/demo/.git"))
	must(t, err)
	put(t, dir, "task/missing/repos/demo/.git", string(raw))
	forged, err := w.Checkouts("demo", "missing", true)
	must(t, err)
	if forged[0].State != "unavailable" || forged[0].Branch != "" {
		t.Fatal(forged)
	}
	_, err = w.Update("review", Change{TaskCopies: str("")})
	must(t, err)
	if _, err = w.Move("review", false); err == nil {
		t.Fatal("moved linked checkout after declaration removed")
	}
	_, err = w.Update("review", Change{TaskCopies: str("demo")})
	must(t, err)
	git("remote", "set-url", "origin", "https://example.invalid/another/demo.git")
	wrong, err := w.Checkouts("demo", "review", true)
	must(t, err)
	if wrong[0].State != "unavailable" || !strings.Contains(wrong[0].Warning, "origin") {
		t.Fatal(wrong)
	}
	if v := w.Validate(true); v.OK {
		t.Fatal("unexpected repository identity accepted")
	}
}

func TestCreationRollbackAfterStaging(t *testing.T) {
	dir := t.TempDir()
	w := openTemp(t, dir)
	put(t, dir, "templates/task/broken/TASK.md", "# <task-id>\n- Status: planned\n")
	put(t, dir, "templates/task/broken/directories.txt", "docs\n"+strings.Repeat("x", 300))
	if _, err := w.NewTask("draft", "broken", Change{}); err == nil {
		t.Fatal("long filename accepted")
	}
	if entries := names(t, filepath.Join(dir, "task")); len(entries) != 0 {
		t.Fatal(entries)
	}
	makeTask(t, w, "draft", "general", Change{})
	if _, err := w.NewTask("draft", "dev", Change{}); err == nil {
		t.Fatal("overwrote task")
	}
}
