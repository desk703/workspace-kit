package workspace

import (
	"encoding/json"
	"os"
	"path/filepath"
	"strings"
	"testing"
)

func TestSharedWorkflow(t *testing.T) {
	dir := t.TempDir()
	put(t, dir, configFile, `{"schemaVersion":1,"workflow":"team.json","exclude":["private"],"repositories":{"app":"local/app"}}`)
	put(t, dir, "team.json", `{"schemaVersion":1,"taskTemplate":"templates/task/TASK.md","repositoryManifest":"workspace.json","exclude":["tmp*"]}`)
	put(t, dir, "workspace.json", `{"schemaVersion":1,"id":"studio","repos":[{"id":"org/app","path":"repos/app"},{"id":"org/docs","path":"repos/docs","role":"Docs"}],"workspaces":[{"id":"org/other","path":"sibling"}]}`)
	put(t, dir, "templates/task/TASK.md", "# Task <task-id>\n- 当前状态（计划中 / 进行中 / 已完成）\n- 下一步（动作）\n\n## 验收\n- 环境与证据\n")
	for _, name := range []string{"tmp123", "private"} {
		put(t, dir, "task/"+name+"/TASK.md", "\xff")
		put(t, dir, "skills/"+name+"/SKILL.md", "hidden")
	}
	w := openTemp(t, dir)
	inv, err := w.Inspect()
	if err != nil || len(inv.Skills) != 0 || len(inv.Repositories) != 2 || inv.Repositories["docs"] != "repos/docs" || inv.Repositories["app"] != "local/app" {
		t.Fatal(inv, err)
	}
	if _, err := w.NewTask("tmp-new"); err == nil {
		t.Fatal("created excluded task")
	}
	task, err := w.NewTask("sample")
	if err != nil {
		t.Fatal(err)
	}
	data, err := os.ReadFile(filepath.Join(dir, task.Path))
	if err != nil || !strings.Contains(string(data), "环境与证据") || !strings.Contains(string(data), "当前状态：计划中") || strings.Contains(string(data), "<task-id>") {
		t.Fatal(string(data), err)
	}
	r, err := w.Tasks()
	if err != nil || len(r.Tasks) != 1 || r.Tasks[0] != task || task.Title != "Task sample" || task.Status != "planned" || task.Next != "" {
		t.Fatal(task, r, err)
	}
}

func TestInvalidConfiguredSources(t *testing.T) {
	dir := t.TempDir()
	put(t, dir, configFile, `{"schemaVersion":1,"taskTemplate":"card.md"}`)
	w := openTemp(t, dir)
	for _, body := range []string{"# missing state", "- Status: done", "- Status: planned\n- Status: active", "\xff"} {
		put(t, dir, "card.md", body)
		if _, err := w.NewTask("invalid"); err == nil {
			t.Fatal(body)
		}
		if _, err := os.Stat(filepath.Join(dir, "task")); !os.IsNotExist(err) {
			t.Fatal("invalid template changed workspace")
		}
	}
	put(t, dir, "card.md", "# <任务名称>\n- 当前状态：计划中\n- 下一步：<负责人、动作>\n")
	got, err := w.NewTask("valid")
	if err != nil || got.Title != "valid" || got.Next != "" {
		t.Fatal(got, err)
	}
	put(t, dir, configFile, `{"schemaVersion":1,"repositoryManifest":"workspace.json"}`)
	w = openTemp(t, dir)
	for _, bad := range []string{`{"schemaVersion":1}`, `{"schemaVersion":2,"repos":[]}`, `{"schemaVersion":1,"repos":[{"id":"org/a","path":"../outside"}]}`, `{"schemaVersion":1,"repos":[{"id":"org/a","path":"a"},{"id":"other/a","path":"b"}]}`} {
		put(t, dir, "workspace.json", bad)
		if _, err := w.Inspect(); err == nil {
			t.Fatal(bad)
		}
	}
}

func TestLegacyFields(t *testing.T) {
	for _, tc := range []struct{ body, status, next string }{
		{"- **当前状态**。已完成。审核通过", "done", ""},
		{"- 状态：已完成。已复核", "done", ""},
		{"- 当前状态　进行中\n- **下一步**。整理证据", "active", "整理证据"},
		{"- 当前状态。已完成初步验证，等待确认", "unknown", ""},
		{"- 当前状态：已完成。待评审。", "unknown", ""},
		{"- Status: planned\n- 状态：已完成", "unknown", ""},
		{"- 当前状态。已合并", "unknown", ""},
	} {
		got, err := parse(strings.NewReader(tc.body), nil)
		if err != nil || got.Status != tc.status || got.Next != tc.next {
			t.Errorf("%q: %+v %v", tc.body, got, err)
		}
	}
}

func TestPartialReport(t *testing.T) {
	dir := t.TempDir()
	put(t, dir, "task/bad/TASK.md", "\xff")
	put(t, dir, "task/good/TASK.md", "- Status: active")
	r, err := openTemp(t, dir).Tasks()
	if err != nil || r.Counts["unknown"] != 1 || r.Counts["active"] != 1 || len(r.Prime().Tasks) != 1 {
		t.Fatal(r, err)
	}
	data, _ := json.Marshal(r.Prime())
	if !strings.Contains(string(data), "task/bad/TASK.md") {
		t.Fatal(string(data))
	}
	put(t, dir, configFile, `{"schemaVersion":1,"tasksDir":"typo"}`)
	r, err = openTemp(t, dir).Tasks()
	data, _ = json.Marshal(r)
	if err != nil || !strings.Contains(string(data), "warnings") {
		t.Fatal(string(data), err)
	}
}
