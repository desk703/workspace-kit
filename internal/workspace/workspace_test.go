package workspace

import (
	"os"
	"path/filepath"
	"strings"
	"testing"
)

func put(t *testing.T, dir, name, content string) {
	t.Helper()
	p := filepath.Join(dir, name)
	if err := os.MkdirAll(filepath.Dir(p), 0755); err != nil {
		t.Fatal(err)
	}
	if err := os.WriteFile(p, []byte(content), 0644); err != nil {
		t.Fatal(err)
	}
}
func openTemp(t *testing.T, dir string) *Workspace {
	t.Helper()
	w, err := Open(dir)
	if err != nil {
		t.Fatal(err)
	}
	t.Cleanup(func() { w.Close() })
	return w
}

func TestCards(t *testing.T) {
	for _, tc := range []struct{ input, status, next string }{
		{"\uFEFF# 一\r\n- 当前状态：受阻\r\n- 下一步：等结果\r\n## 历史\r\n- 当前状态：已完成", "blocked", "等结果"},
		{"| 当前状态 | 进行中 |\n| Next | check: run |", "active", "check: run"},
		{"- Status: review\n- Next: 确认：标题", "review", "确认：标题"},
		{"- 当前状态：待评审\n~~~\n- Status: planned", "review", ""},
		{"- Status: planned\n- Status: done", "unknown", ""},
		{"- 当前状态：已完成初步验证\n- 下一步：过时", "unknown", ""},
		{"- Status: done\n- Next: old", "done", ""},
		{"# no status", "unknown", ""},
	} {
		got, err := parse(strings.NewReader(tc.input), nil)
		if err != nil || got.Status != tc.status || got.Next != tc.next {
			t.Errorf("%s: %+v %v", tc.input, got, err)
		}
	}
	for _, s := range []string{"\xff", strings.Repeat("a", 70000)} {
		if _, err := parse(strings.NewReader(s), nil); err == nil {
			t.Error("accepted broken header")
		}
	}
}

func TestPrimeLimitAndIsolation(t *testing.T) {
	dir := t.TempDir()
	for _, id := range []string{"b", "a", "c", "d", "e", "f"} {
		put(t, dir, "task/"+id+"/TASK.md", "- Status: planned")
	}
	put(t, dir, "task/z/TASK.md", "- Status: active")
	put(t, dir, "task/x/TASK.md", "- Status: done")
	put(t, dir, "task/y/TASK.md", "free text")
	for _, p := range []string{"archive/task/old", "task/a/local", "project/task/x", "task/.hidden"} {
		put(t, dir, p+"/TASK.md", "- Status: active")
	}
	r, err := openTemp(t, dir).Tasks()
	if err != nil {
		t.Fatal(err)
	}
	p := r.Prime()
	if len(r.Tasks) != 9 || len(p.Tasks) != 5 || p.Counts["done"] != 1 || p.Counts["unknown"] != 1 || p.Tasks[0].ID != "z" || p.Tasks[1].ID != "a" {
		t.Fatal(p)
	}
	for _, task := range p.Tasks {
		if strings.Contains(task.Path, "\\") {
			t.Fatal(task.Path)
		}
	}
}

func TestOverridesAndDiscovery(t *testing.T) {
	dir := t.TempDir()
	put(t, dir, "base.json", `{"schemaVersion":1,"guide":"guide.md","tasksDir":"jobs","statusAliases":{"等待":"blocked","完毕":"done"},"repositories":{"client":"repos/acme"}}`)
	put(t, dir, "guide.md", "guide")
	put(t, dir, configFile, `{"schemaVersion":1,"workflow":"base.json","tasksDir":"my tasks","statusAliases":{"等待":"review"}}`)
	put(t, dir, "my tasks/任务/TASK.md", "- 当前状态：等待")
	put(t, dir, "my tasks/完成/TASK.md", "- 当前状态：完毕")
	put(t, dir, "skills/demo/SKILL.md", "demo")
	w := openTemp(t, dir)
	r, err := w.Tasks()
	if err != nil || r.Counts["review"] != 1 || r.Counts["done"] != 1 || r.Guide != "guide.md" {
		t.Fatal(r, err)
	}
	inv, err := w.Inspect()
	if err != nil || len(inv.Skills) != 1 || inv.Repositories["client"] != "repos/acme" {
		t.Fatal(inv, err)
	}
}

func TestInvalidConfig(t *testing.T) {
	for _, config := range []string{
		`{}`, `{"schemaVersion":2}`, `{"schemaVersion":1}{}`, `{"schemaVersion":1,"taskDir":"typo"}`,
		`{"schemaVersion":1,"tasksDir":"../task"}`, `{"schemaVersion":1,"guide":"C:/outside"}`,
		`{"schemaVersion":1,"workflow":"missing"}`, `{"schemaVersion":1,"skillsDir":"/etc"}`,
		`{"schemaVersion":1,"statusAliases":{"planned":"done"}}`,
		`{"schemaVersion":1,"checks":{"test":{"command":[]}}}`,
		`{"schemaVersion":1,"taskTemplate":"../other.md"}`,
		`{"schemaVersion":1,"repositoryManifest":"/somewhere.json"}`,
		`{"schemaVersion":1,"exclude":["["]}`,
		`{"schemaVersion":1,"exclude":["nested/*"]}`,
	} {
		dir := t.TempDir()
		put(t, dir, configFile, config)
		if w, err := Open(dir); err == nil {
			w.Close()
			t.Errorf("accepted %s", config)
		}
	}
}

func TestCreateOnly(t *testing.T) {
	dir := t.TempDir()
	if err := Init(dir); err != nil {
		t.Fatal(err)
	}
	if err := Init(dir); err == nil {
		t.Fatal("replaced configuration")
	}
	w := openTemp(t, dir)
	for _, id := range []string{"", "../evil", "task/name", ".git", "D:/x"} {
		if _, err := w.NewTask(id); err == nil {
			t.Fatal(id)
		}
	}
	card, err := w.NewTask("first")
	if err != nil {
		t.Fatal(err)
	}
	r, err := w.Tasks()
	if err != nil || len(r.Tasks) != 1 || r.Tasks[0] != card {
		t.Fatal(r, err)
	}
	put(t, dir, card.Path, "original")
	if _, err := w.NewTask("first"); err == nil {
		t.Fatal("reused task")
	}
	if b, err := os.ReadFile(filepath.Join(dir, card.Path)); err != nil || string(b) != "original" {
		t.Fatal("overwrote original")
	}
}

func TestLinkedTasks(t *testing.T) {
	dir, outside := t.TempDir(), t.TempDir()
	put(t, outside, "a/TASK.md", "- Status: active")
	if err := os.Symlink(outside, filepath.Join(dir, "task")); err != nil {
		t.Skip(err)
	}
	w := openTemp(t, dir)
	if _, err := w.Tasks(); err == nil {
		t.Fatal("read linked tasks")
	}
	if _, err := w.NewTask("new"); err == nil {
		t.Fatal("wrote through link")
	}
}
