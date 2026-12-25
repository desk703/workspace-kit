package workspace

import (
	"encoding/json"
	"fmt"
	"github.com/desk703/workspace-kit/internal/i18n"
	"os"
	"path/filepath"
	"slices"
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
	if _, err := os.Stat(filepath.Join(dir, configFile)); os.IsNotExist(err) {
		if err = Init(dir, "team", i18n.English); err != nil {
			t.Fatal(err)
		}
	}
	w, err := Open(dir)
	if err != nil {
		t.Fatal(err)
	}
	t.Cleanup(func() { w.Close() })
	return w
}

func must(t *testing.T, err error) {
	t.Helper()
	if err != nil {
		t.Fatal(err)
	}
}
func str(s string) *string { return &s }
func makeTask(t *testing.T, w *Workspace, id, kind string, c Change) Task {
	t.Helper()
	card, err := w.NewTask(id, kind, c)
	must(t, err)
	return card
}
func names(t *testing.T, dir string) []string {
	t.Helper()
	files, err := os.ReadDir(dir)
	must(t, err)
	out := []string{}
	for _, f := range files {
		out = append(out, f.Name())
	}
	return out
}

func TestInit(t *testing.T) {
	dir := t.TempDir()
	if _, err := Discover(dir); err == nil {
		t.Fatal("unconfigured directory")
	}
	must(t, Init(dir, "team", i18n.Chinese))
	if !slices.Equal(names(t, dir), []string{".gitignore", "AGENTS.md", "context", configFile}) {
		t.Fatal(names(t, dir))
	}
	if Init(dir, "team", i18n.English) == nil {
		t.Fatal("double init")
	}
	w := openTemp(t, dir)
	if v := w.Check(); !v.OK {
		t.Fatal(v)
	}
	other := t.TempDir()
	put(t, other, "AGENTS.md", "custom")
	must(t, Init(other, "other", i18n.English))
	data, err := os.ReadFile(filepath.Join(other, "AGENTS.md"))
	must(t, err)
	if string(data) != "custom" {
		t.Fatal("overwritten")
	}
	must(t, w.Link("other", other, false))
	if w.Link("other", other, false) == nil || w.Link("self", dir, false) == nil {
		t.Fatal("duplicate/self link")
	}
	if v := w.Check(); !v.OK {
		t.Fatal(v)
	}
	must(t, w.Link("other", "", true))
	if _, err := Open(other); err != nil {
		t.Fatal(err)
	}
}
func TestStrictConfig(t *testing.T) {
	for _, s := range []string{`{"schemaVersion":2,"name":"missing"}`, `{"schemaVersion":2,"id":"team","name":"A","exclude":["["]}`, `{"schemaVersion":2,"id":"team","name":"A","links":{"other":"../other"}}`, `{"schemaVersion":1}`, `{"schemaVersion":2,"id":"test","name":"x","tasksDir":"other"}`, `{"schemaVersion":2,"id":"test","name":"x","workflow":"a"}`, `{"schemaVersion":2,"id":"test","name":"x","repositories":{"a":"bad"}}`, `{"schemaVersion":2,"id":"test","name":"x"}{}`} {
		dir := t.TempDir()
		put(t, dir, configFile, s)
		if _, err := Open(dir); err == nil {
			t.Error(s)
		}
	}
}
func TestTemplateShapes(t *testing.T) {
	dir := t.TempDir()
	w := openTemp(t, dir)
	for k, sub := range map[string][]string{"general": {}, "dev": {"docs", "local", "repos", "test"}, "debug": {"docs", "local", "test"}, "research": {"docs", "local", "output"}} {
		task := makeTask(t, w, k, k, Change{})
		got := names(t, filepath.Join(dir, "task", k))
		if !slices.Equal(got, append([]string{"AGENTS.md", "TASK.md"}, sub...)) || task.Kind != k || task.Status != "planned" {
			t.Error(task, got)
		}
	}
	if v := w.Check(); !v.OK {
		t.Fatal(v)
	}
}

func TestOverrideAndIsolation(t *testing.T) {
	dir := t.TempDir()
	w := openTemp(t, dir)
	makeTask(t, w, "one", "dev", Change{})
	original, _ := w.Detail("one", true, false)
	put(t, dir, "templates/task/dev/TASK.md", "# <task-id>\n- Status: planned\n## Custom\n")
	put(t, dir, "templates/task/dev/AGENTS.md", "Additional note")
	put(t, dir, "templates/task/dev/directories.txt", "docs/review\n")
	put(t, dir, "templates/task/dev/examples/article.md", "<task-id>")
	makeTask(t, w, "two", "dev", Change{})
	if _, err := w.root.Stat("task/two/test"); !os.IsNotExist(err) {
		t.Fatal("merged defaults")
	}
	if err := w.directory("task/two/docs/review", false); err != nil {
		t.Fatal(err)
	}
	if text, _ := w.document("task/two/examples/article.md"); text != "two" {
		t.Fatal(text)
	}
	if text, _ := w.document("task/two/AGENTS.md"); !strings.Contains(text, "Additional note") || !strings.Contains(text, "wk") {
		t.Fatal(text)
	}
	if current, _ := w.Detail("one", true, false); current.Body != original.Body {
		t.Fatal("changed earlier instance")
	}
	put(t, dir, "templates/task/dev/directories.txt", "../bad")
	if _, err := w.NewTask("bad", "dev", Change{}); err == nil {
		t.Fatal("accepted traversal")
	}
	put(t, dir, "templates/task/dev/directories.txt", "TASK.md")
	if _, err := w.NewTask("bad", "dev", Change{}); err == nil {
		t.Fatal("collision")
	}
	if got := names(t, filepath.Join(dir, "task")); !slices.Equal(got, []string{"one", "two"}) {
		t.Fatal(got)
	}
}
func TestParentAndArchive(t *testing.T) {
	w := openTemp(t, t.TempDir())
	makeTask(t, w, "p", "dev", Change{})
	makeTask(t, w, "sub", "research", Change{Parent: str("p")})
	if _, err := w.Update("p", Change{Parent: str("sub")}); err == nil {
		t.Fatal("cycle")
	}
	if _, err := w.NewTask("other", "general", Change{Parent: str("absent")}); err == nil {
		t.Fatal("missing parent")
	}
	_, err := w.Move("p", false)
	must(t, err)
	if _, err = w.NewTask("p", "general", Change{}); err == nil {
		t.Fatal("reuse archived id")
	}
	tasks, err := w.Tasks(Filter{Parent: "p"})
	must(t, err)
	if len(tasks) != 1 || tasks[0].ID != "sub" || tasks[0].Status != "planned" {
		t.Fatal(tasks)
	}
	if v := w.Check(); !v.OK {
		t.Fatal(v)
	}
	_, err = w.Move("p", true)
	must(t, err)
	_, err = w.Update("sub", Change{Parent: str("")})
	must(t, err)
	if s, err := w.lookup("sub"); err != nil || s.ParentID != "" {
		t.Fatal(s, err)
	}
}
func TestScopeDoesNotScanSiblings(t *testing.T) {
	dir := t.TempDir()
	w := openTemp(t, dir)
	put(t, dir, "domains/research/AGENTS.md", "follow the original")
	put(t, dir, "domains/publishing/style.md", "style")
	put(t, dir, "domains/unused/AGENTS.md", "unrelated")
	makeTask(t, w, "write", "dev", Change{Domain: str("publishing"), Related: str("research")})
	card, _, _ := w.card("write", false)
	a, err := w.View("task/write/test")
	must(t, err)
	if card.Domain != "publishing" || a.Task.ID != "write" || !slices.Contains(a.Entries, "domains/research/AGENTS.md") || !slices.Contains(a.Entries, "domains/publishing/") {
		t.Fatal(a)
	}
	for i := 0; i < 120; i++ {
		put(t, dir, fmt.Sprintf("task/unrelated-%d/TASK.md", i), "invalid")
	}
	b, err := w.View("task/write/test")
	must(t, err)
	x, _ := json.Marshal(a)
	y, _ := json.Marshal(b)
	if string(x) != string(y) || strings.Contains(string(y), "unused") {
		t.Fatal(string(y))
	}
	for _, loc := range []string{".", "domains/research", "task"} {
		v, err := w.View(loc)
		must(t, err)
		if v.Task != nil {
			t.Fatal("unexpected default", loc)
		}
	}
	put(t, dir, "task/write/repos/sample/.git", "gitdir: fixture")
	if _, err := Discover(filepath.Join(dir, "task/write/repos/sample")); err == nil {
		t.Fatal("crossed Git marker")
	}
}
func TestTaskCheckout(t *testing.T) {
	dir := t.TempDir()
	w := openTemp(t, dir)
	must(t, w.Register("demo", "org/demo", false))
	for _, id := range []string{"one", "two"} {
		makeTask(t, w, id, "dev", Change{Repos: str("demo"), TaskCopies: str("demo")})
		put(t, dir, "task/"+id+"/repos/demo/.git", "test")
		r, err := w.Checkouts("demo", id, false)
		must(t, err)
		if !r[0].TaskCopy || r[0].Path != filepath.Join(dir, "task", id, "repos/demo") {
			t.Fatal(r)
		}
	}
	if w.Register("demo", "", true) == nil {
		t.Fatal("removed referenced repo")
	}
	if _, err := w.Move("one", false); err == nil {
		t.Fatal("moved checkout")
	}
}
func TestBadInputs(t *testing.T) {
	dir := t.TempDir()
	w := openTemp(t, dir)
	for _, id := range []string{".", "../bad", "one/sub", "one\\sub", "bad:name", "", strings.Repeat("a", 81)} {
		if _, err := w.NewTask(id, "general", Change{}); err == nil {
			t.Fatal(id)
		}
	}
	if _, err := w.NewTask("demo", "missing", Change{}); err == nil {
		t.Fatal("unknown kind")
	}
	makeTask(t, w, "demo", "general", Change{})
	if _, err := w.Update("demo", Change{Next: str("one\n- Status: done")}); err == nil {
		t.Fatal("multi-line input")
	}
	put(t, dir, "task/demo/TASK.md", "# x\n- Kind: dev\n- Status: planned\n- 当前状态：受阻\n")
	if _, err := w.Update("demo", Change{Status: str("done")}); err == nil {
		t.Fatal("duplicate state")
	}
	if v := w.Check(); v.OK {
		t.Fatal("check missed bad card")
	}
}
func TestSymlinkRejection(t *testing.T) {
	dir := t.TempDir()
	w := openTemp(t, dir)
	out := t.TempDir()
	if err := os.Symlink(out, filepath.Join(dir, "task")); err != nil {
		t.Skip(err)
	}
	if _, err := w.NewTask("x", "dev", Change{}); err == nil {
		t.Fatal("accepted symlink")
	}
	if len(names(t, out)) != 0 {
		t.Fatal("escaped")
	}
	put(t, dir, "templates/task/dev/TASK.md", "# demo\n- Status: planned\n")
	must(t, os.Symlink(out, filepath.Join(dir, "templates/task/dev/bad")))
	if _, err := w.Template("dev"); err == nil {
		t.Fatal("template link")
	}
}

func TestMaterialWarnings(t *testing.T) {
	dir := t.TempDir()
	w := openTemp(t, dir)
	makeTask(t, w, "a", "general", Change{})
	put(t, dir, "task/a/TASK.md", "# A\n- Kind: general\n- Status: active\n## Current work\n[report](docs/results.md)\n[external](https://example.invalid)\n~~~\n[example](docs/fake.md)\n~~~")
	v := w.Check()
	if !v.OK || len(v.Findings) != 1 || v.Findings[0].Level != "warning" || v.Findings[0].Path != "task/a/docs/results.md" {
		t.Fatal(v)
	}
	put(t, dir, "task/a/docs/results.md", "review")
	if v = w.Check(); !v.OK || len(v.Findings) != 0 {
		t.Fatal(v)
	}
}

func TestTemplateDependencyBoundary(t *testing.T) {
	dir := t.TempDir()
	w := openTemp(t, dir)
	const starter = "# <task-id>\n- Status: planned\n"
	const path = "templates/task/brief/"
	for _, input := range []string{"- Parent: unknown", "- Repos: absent", "- Domain: missing", "- Related: missing", "- Task Copies: absent", "- Kind: wrong", "- Status: active"} {
		put(t, dir, path+"TASK.md", starter+input)
		if _, err := w.NewTask("work", "brief", Change{}); err == nil {
			t.Fatalf("accepted %s", input)
		}
		if _, err := w.root.Stat("task/work"); !os.IsNotExist(err) {
			t.Fatal("created partial task", err)
		}
		if v := w.Check(); v.OK {
			t.Fatalf("invalid starter passed check: %s", input)
		}
	}
	put(t, dir, path+"docs/input.md", "source")
	put(t, dir, path+"test/data.txt", "fixture")
	put(t, dir, path+"TASK.md", starter+"## Materials\n<!-- [hint](docs/hint.md) -->\n[brief](docs/input.md) [data](test/data.txt#part) [draft](output/later.md) [evidence](local/proof.txt) [manual](https://example.invalid)\n~~~\n[example](docs/ignored.md)\n~~~")
	makeTask(t, w, "work", "brief", Change{})
	if body, err := w.document("task/work/docs/input.md"); err != nil || body != "source" {
		t.Fatal(body, err)
	}
	if v := w.Check(); !v.OK || len(v.Findings) != 2 {
		t.Fatal(v)
	}
}

func TestTemplateCopiesAndOverrides(t *testing.T) {
	dir := t.TempDir()
	w := openTemp(t, dir)
	must(t, w.Register("app", "team/app", false))
	const base = "templates/task/brief/"
	put(t, dir, base+"TASK.md", "# <task-id>\n- Status: planned\n- Repos: app\n- Task Copies: app\n")
	put(t, dir, base+"directories.txt", "repos/app\n")
	if _, err := w.Template("brief"); err != nil {
		t.Fatal(err)
	}
	if _, err := w.NewTask("review", "brief", Change{TaskCopies: str("")}); err == nil {
		t.Fatal("accepted output after clearing the copy declaration")
	}
	makeTask(t, w, "review", "brief", Change{})
	if v := w.Check(); !v.OK || len(v.Findings) != 0 {
		t.Fatal(v)
	}
	put(t, dir, base+"directories.txt", "")
	put(t, dir, base+"repos/app", "file")
	put(t, dir, "templates/task/Bad/TASK.md", "invalid ID")
	if v := w.Check(); v.OK || len(v.Findings) != 2 || v.Findings[1].Path != "templates/task/brief" || v.Findings[1].Code != "template.invalid" {
		t.Fatal("invalid ID masked a separate template issue", v)
	}
}

func TestLocalDirectoryLink(t *testing.T) {
	dir := t.TempDir()
	w := openTemp(t, dir)
	if err := os.Symlink("context", filepath.Join(dir, "local")); err != nil {
		t.Skip(err)
	}
	if v := w.Check(); v.OK || len(v.Findings) != 1 || v.Findings[0].Path != "local" || v.Findings[0].Code != "structure.invalid" {
		t.Fatal(v)
	}
}
