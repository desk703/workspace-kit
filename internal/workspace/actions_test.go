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
	before := "\uFEFF# 样例\r\n- **当前状态**。计划中\r\n- 下一步：\r\n"
	body := "## 本轮工作\r\n原始 A，排除 B。[参考](../other/TASK.md)\r\n## 历史\r\n- 当前状态：已完成\r\n不要恢复旧候选"
	put(t, dir, "task/one/TASK.md", before+body)
	put(t, dir, "task/one/NEXT.md", "ignored")
	initial, err := w.Detail("one", false, true)
	if err != nil || initial.Resume == "" || len(initial.Handoff) == 0 || len(initial.Related) != 1 || !strings.Contains(initial.Current, "排除 B") || strings.Contains(initial.Current, "旧候选") {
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

func TestLegacyUpdate(t *testing.T) {
	dir := t.TempDir()
	w := openTemp(t, dir)
	status, next := "active", "进度"
	c := Change{Status: &status, Next: &next}
	for _, src := range []string{
		"- Status: done\n- 当前状态：受阻\n",
		"- 当前状态：已完成。有人已复核\n- 下一步：重新评审",
		"- 状态：自定义状态\n- 下一步：待判断",
		"- Status: planned\n- Next: 1\n- Next: 2",
	} {
		put(t, dir, "task/a/TASK.md", src)
		if _, err := w.Update("a", c); err == nil {
			t.Fatal("overwrote ambiguous header")
		}
		if d, _ := w.Detail("a", true, false); d.Body != src {
			t.Fatal(d)
		}
	}
	src := "# 旧卡\r\n说明\r\n## 例子\r\n- Status: done"
	put(t, dir, "task/a/TASK.md", src)
	if _, err := w.Update("a", c); err == nil {
		t.Fatal("auto-migration")
	}
	c.DryRun = true
	preview, err := w.Update("a", c)
	if err != nil || !strings.Contains(preview.Body, "当前状态：进行中\r\n") {
		t.Fatal(preview, err)
	}
	if d, _ := w.Detail("a", true, false); d.Body != src {
		t.Fatal("preview wrote task")
	}
	c.DryRun, c.AddFields = false, true
	if _, err := w.Update("a", c); err != nil {
		t.Fatal(err)
	}
	if d, _ := w.Detail("a", true, false); d.Body != preview.Body {
		t.Fatal("preview drift")
	}
	next = "oops\n- Status: done"
	if _, err := w.Update("a", c); err == nil {
		t.Fatal("multiline next")
	}
	next = "ok"
	got, err := w.edit("| 当前状态 | 计划中 |\n| Next | old |", c)
	if err != nil || got != "| 当前状态 | 进行中 |\n| Next | ok |" {
		t.Fatal(got, err)
	}
}

func TestConcurrentTaskUpdates(t *testing.T) {
	for _, id := range []string{"a", "a/c"} {
		t.Run(id, func(t *testing.T) {
			dir := t.TempDir()
			w := openTemp(t, dir)
			if _, err := w.NewTask("a"); err != nil {
				t.Fatal(err)
			}
			if id != "a" {
				if _, err := w.NewTask(id); err != nil {
					t.Fatal(err)
				}
				put(t, dir, "task/a/.wk-update.lock", "parent writer")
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
}

func TestBoundariesAndExclusions(t *testing.T) {
	dir := t.TempDir()
	put(t, dir, configFile, `{"schemaVersion":1,"exclude":["tmp*"],"skillsDir":"shared/skills","tasksDir":"计划/任务"}`)
	w := openTemp(t, dir)
	if _, err := w.NewTask("one"); err != nil {
		t.Fatal(err)
	}
	local := filepath.Join(dir, "计划", "任务", "one", "local")
	a, err := Discover(local)
	if err != nil {
		t.Fatal(err)
	}
	found := openTemp(t, a)
	if id, err := found.TaskID(local); err != nil || id != "one" {
		t.Fatal(id, err)
	}
	put(t, local, "repo/.git", "gitdir: elsewhere")
	put(t, local, "repo/inner/data", "")
	inner := filepath.Join(local, "repo", "inner")
	if r, _ := Discover(inner); r == a {
		t.Fatal("escaped .git boundary")
	}
	put(t, local, "repo/"+configFile, "bad json")
	r, _ := Discover(inner)
	if _, err := Open(r); err == nil {
		t.Fatal("ignored malformed nearest config")
	}
	for _, id := range []string{"tmp-one", "../test", "bad/sub", "..", ".hidden"} {
		if _, err := w.Skill(id, true); err == nil {
			t.Fatal(id)
		}
		if _, err := w.NewSkill(id); err == nil {
			t.Fatal(id)
		}
		if _, err := w.Detail(id, false, false); err == nil {
			t.Fatal(id)
		}
		if _, err := w.Update(id, Change{}); err == nil {
			t.Fatal(id)
		}
	}
	if err := os.Symlink(filepath.Join(dir, "计划", "任务", "one"), filepath.Join(dir, "计划", "任务", "link")); err != nil {
		t.Skip(err)
	}
	if _, err := w.Detail("link", false, false); err == nil {
		t.Fatal("followed linked task")
	}
	status := "active"
	if _, err := w.Update("link", Change{Status: &status}); err == nil {
		t.Fatal("wrote linked task")
	}
	if err := os.Symlink(local, filepath.Join(dir, "shared")); err != nil {
		t.Fatal(err)
	}
	if _, err := w.NewSkill("bad-link"); err == nil {
		t.Fatal("followed parent symlink")
	}
}

func TestSkills(t *testing.T) {
	dir := t.TempDir()
	put(t, dir, configFile, `{"schemaVersion":1,"exclude":["tmp*"],"skillsDir":"team/methods"}`)
	w := openTemp(t, dir)
	put(t, dir, "team/methods/tmp-one/SKILL.md", "invalid")
	put(t, dir, "team/methods/AGENTS.md", "selection")
	put(t, dir, "team/methods/shared/script", "skip")
	if s, err := w.NewSkill("image-review"); err != nil || s.Problem == "" {
		t.Fatal(s, err)
	}
	if _, err := w.NewSkill("image-review"); err == nil {
		t.Fatal("overwrote skill")
	}
	put(t, dir, "team/methods/image-review/SKILL.md", "---\nname: image-review\ndescription: >-\n  line one\n  line two\n---\nmethod")
	skills, err := w.Skills()
	if err != nil || len(skills) != 1 || len(w.Routes()) != 1 || skills[0].Description != "line one line two" || skills[0].Body != "" || skills[0].Problem != "" {
		t.Fatal(skills, err)
	}
	if s, err := w.Skill("image-review", true); err != nil || !strings.HasSuffix(s.Body, "method") {
		t.Fatal(s, err)
	}
	put(t, dir, "team/methods/bad/SKILL.md", "---\nname: other\ndescription: no\n---")
	if s, _ := w.Skill("bad", false); s.Problem == "" {
		t.Fatal(s)
	}
}

func TestRepositoryMapping(t *testing.T) {
	dir := t.TempDir()
	put(t, dir, configFile, `{"schemaVersion":1,"repositoryManifest":"repos.json"}`)
	put(t, dir, "repos.json", `{"schemaVersion":1,"repos":[{"id":"org/demo","path":"repos/demo"}]}`)
	put(t, dir, "local_repo_map.json", `{"demo":"other/本地 工作区"}`)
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
	put(t, dir, "task/demo/TASK.md", "# Demo\n- Status: review\n## 本轮工作\n<!-- candidate pending -->\n## History\nApproved A\n[peer](../peer/TASK.md)")
	d, err := openTemp(t, dir).Detail("demo", false, true)
	if err != nil || d.Current != "" || len(d.Warnings) < 2 || len(d.Related) != 1 || strings.Contains(d.Header, "Approved A") {
		t.Fatal(d, err)
	}
}
