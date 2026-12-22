package workspace

import (
	"os"
	"path/filepath"
	"slices"
	"strings"
	"testing"
)

func TestChildTemplateAndLookup(t *testing.T) {
	root := t.TempDir()
	put(t, root, configFile, `{"schemaVersion":1,"tasksDir":"计划/work","exclude":["tmp*"],"taskTemplate":"template.md","guide":"guide.md","statusAliases":{"复核":"review"}}`)
	put(t, root, "guide.md", "instructions")
	put(t, root, "skills/SKILLS.md", "selection")
	put(t, root, "template.md", "\uFEFF# <task-id>\r\n| Kind | custom |\r\n| 负责人 | 待定 |\r\n- 当前状态：计划中\r\n- 下一步：\r\n## 验收\r\n保留结论\r\n- Kind: ignored\r\n")
	put(t, root, "计划/work/旧卡/TASK.md", "- 当前状态：复核\n- Owner: team\n## 验收\n待定")
	w := openTemp(t, root)
	if r, err := w.Children("旧卡"); err != nil || r.Tasks == nil || len(r.Tasks) != 0 || len(r.Warnings) != 0 {
		t.Fatal(r, err)
	}
	kind := "自定-1"
	task, err := w.NewTaskWithKind("旧卡/first", &kind)
	if err != nil || task.Title != "旧卡/first" || task.Owner != "待定" || task.Kind != kind {
		t.Fatal(task, err)
	}
	for rel, id := range map[string]string{".": "", "计划/work": "", "计划/work/旧卡": "旧卡", "计划/work/旧卡/subtask/first": task.ID, "计划/work/旧卡/subtask/first/local": task.ID} {
		c := w.Context(filepath.Join(root, rel))
		if id == "" {
			if c.State != "none" || c.Task != nil {
				t.Fatal(c)
			}
		} else if c.Task == nil || c.Task.ID != id || c.Guide != "guide.md" || !slices.Equal(c.Routes, []string{"skills/SKILLS.md"}) {
			t.Fatal(c)
		}
	}
	put(t, root, "计划/work/旧卡/subtask/tmp-one/TASK.md", "- Status: active")
	put(t, root, "计划/work/旧卡/subtask/first/subtask/nested/TASK.md", "- Status: active")
	put(t, root, "计划/work/旧卡/subtask/other/TASK.md", "- 状态：复核")
	r, err := w.Children("旧卡")
	if err != nil || len(r.Tasks) != 2 || r.Tasks[1] != task || r.Counts["review"] != 1 {
		t.Fatal(r, err)
	}
	owner, status := "小组 A", "done"
	d, err := w.Update(task.ID, Change{Owner: &owner, Status: &status})
	if err != nil || d.Task.Kind != kind || d.Task.Owner != owner {
		t.Fatal(d, err)
	}
	raw, err := w.Detail(task.ID, true, false)
	if err != nil || !strings.Contains(raw.Body, "| Kind | 自定-1 |\r\n| 负责人 | 小组 A |") || !strings.HasSuffix(raw.Body, "## 验收\r\n保留结论\r\n- Kind: ignored\r\n") {
		t.Fatal(raw, err)
	}
	parent, err := w.Detail("旧卡", true, false)
	if err != nil || parent.Task.Status != "review" || parent.Task.Owner != "team" || !strings.HasSuffix(parent.Body, "待定") {
		t.Fatal(parent, err)
	}
}

func TestChildValidation(t *testing.T) {
	root := t.TempDir()
	put(t, root, configFile, `{"schemaVersion":1,"exclude":["tmp*"]}`)
	w := openTemp(t, root)
	for _, p := range []string{"p", "tmp-parent", ".hidden"} {
		put(t, root, "task/"+p+"/TASK.md", "- Status: active")
	}
	put(t, root, "task/orphan/subtask/c/TASK.md", "- Status: active")
	put(t, root, "task/p/subtask/tmp-c/TASK.md", "- Status: active")
	put(t, root, "task/p/subtask/c/TASK.md", "- Status: active")
	status := "done"
	for _, id := range []string{"p/", "/c", "p//c", "p/c/d", "p/subtask/c", "p/..", "p/../c", "p/./c", "p/\\c", "p/C:", "p/.hidden", "p/tmp-c", "tmp-parent/c", ".hidden/c", "orphan/c", "orphan/new", "missing/new"} {
		if _, err := w.NewTask(id); err == nil {
			t.Errorf("created %q", id)
		}
		if _, err := w.Detail(id, false, false); err == nil {
			t.Errorf("read %q", id)
		}
		if _, err := w.Update(id, Change{Status: &status}); err == nil {
			t.Errorf("updated %q", id)
		}
	}
	for _, id := range []string{"orphan", "p/c", "tmp-parent", "..", ""} {
		if _, err := w.Children(id); err == nil {
			t.Errorf("listed %q", id)
		}
	}
	if _, err := os.Stat(filepath.Join(root, "task", "missing")); !os.IsNotExist(err) {
		t.Fatal(err)
	}
}

func TestChildSymlinks(t *testing.T) {
	for _, link := range []string{"p", "p/TASK.md", "p/subtask", "p/subtask/c", "p/subtask/c/TASK.md"} {
		t.Run(link, func(t *testing.T) {
			root := t.TempDir()
			for _, name := range []string{"p/TASK.md", "p/subtask/c/TASK.md"} {
				if strings.HasPrefix(name, link) {
					name = "other" + strings.TrimPrefix(name, link)
				}
				put(t, root, "task/"+name, "- Status: planned")
			}
			dst := filepath.Join(root, "task", link)
			if err := os.MkdirAll(filepath.Dir(dst), 0755); err != nil {
				t.Fatal(err)
			}
			if err := os.Symlink(filepath.Join(root, "task", "other"), dst); err != nil {
				t.Skip(err)
			}
			w := openTemp(t, root)
			if r, err := w.Children("p"); err == nil && len(r.Tasks) > 0 {
				t.Fatal(r)
			}
			if _, err := w.NewTask("p/c"); err == nil {
				t.Fatal("created through link")
			}
			if _, err := w.Detail("p/c", true, false); err == nil {
				t.Fatal("read through link")
			}
			status := "done"
			if _, err := w.Update("p/c", Change{Status: &status}); err == nil {
				t.Fatal("updated through link")
			}
		})
	}
}

func TestKindEdits(t *testing.T) {
	w := openTemp(t, t.TempDir())
	for _, kind := range []string{"bad\n- Status: done", "x\r", "\xff", "x\x00y"} {
		if _, err := w.NewTaskWithKind("bad", &kind); err == nil {
			t.Fatalf("accepted %q", kind)
		}
	}
	kind := "Research/v2"
	body := "- Status: active\n- **Kind**：调研\n## 本轮工作\n- Kind: history"
	got, err := w.edit(body, Change{Kind: &kind})
	if err != nil || got != strings.Replace(body, "调研", kind, 1) {
		t.Fatal(got, err)
	}
	dupe := "- Kind: second\n" + body
	if task, err := parse(strings.NewReader(dupe), nil); err != nil || task.Status != "active" || task.Kind != "" {
		t.Fatal(task, err)
	}
	if _, err := w.edit(dupe, Change{Kind: &kind}); err == nil {
		t.Fatal("edited ambiguous metadata")
	}
	status := "blocked"
	if got, err := w.edit(dupe, Change{Status: &status}); err != nil || got != strings.Replace(dupe, "active", status, 1) {
		t.Fatal(got, err)
	}
}
