package main

import (
	"encoding/json"
	"fmt"
	"io/fs"
	"maps"
	"os"
	"path/filepath"
	"slices"
	"strings"
	"testing"

	"github.com/desk703/workspace-kit/internal/workspace"
)

// Keep relative links intact, including links between sibling workspaces.
// Even when testing an older executable, never run it on the source examples.
func exampleTree(t *testing.T) string {
	t.Helper()
	root := t.TempDir()
	if err := os.CopyFS(root, os.DirFS("../../examples")); err != nil {
		t.Fatal(err)
	}
	return root
}

func snapshot(t *testing.T, root string) map[string]string {
	t.Helper()
	tree := map[string]string{}
	err := filepath.WalkDir(root, func(path string, d fs.DirEntry, err error) error {
		if err != nil {
			return err
		}
		switch {
		case d.IsDir():
			tree[path] = "dir"
		case d.Type()&os.ModeSymlink != 0:
			dst, e := os.Readlink(path)
			tree[path] = "link:" + dst
			return e
		default:
			tree[path] = "file:" + fixtureText(t, path)
		}
		return nil
	})
	if err != nil {
		t.Fatal(err)
	}
	return tree
}

func rejectUnchanged(t *testing.T, root string, args ...string) {
	t.Helper()
	before := snapshot(t, root)
	invokeWK(t, 1, args...)
	if !maps.Equal(before, snapshot(t, root)) {
		t.Fatalf("failed %q changed files", args)
	}
}

func TestExampleWorkspaces(t *testing.T) {
	root := exampleTree(t)
	before := snapshot(t, root)
	for _, tc := range []struct{ dir, id string }{
		{"minimal", "starter"}, {"team", "team-zh"}, {"team-en", "team-en"},
		{"organization/company-root", "orchard"}, {"organization/app-workspace", "orchard-app"},
		{"organization/design-workspace", "orchard-design"}, {"organization/content-workspace", "orchard-content"},
	} {
		t.Run(tc.id, func(t *testing.T) {
			dir := filepath.Join(root, tc.dir)
			text, _ := invokeWK(t, 0, "--root", dir, "--json")
			var d struct {
				WorkspaceID, Root string
				Result            workspace.View
			}
			if err := json.Unmarshal([]byte(text), &d); err != nil || d.WorkspaceID != tc.id || !samePath(t, dir, d.Root) || d.Result.Scope != "workspace" || d.Result.Task != nil || !slices.Contains(d.Result.Entries, "context/") {
				t.Fatal(err, text)
			}
			invokeWK(t, 0, "--root", dir, "check")
			if v := result[workspace.Validation](t, "--root", dir, "check"); !v.OK || len(v.Findings) != 0 {
				t.Fatal("unexpected findings in official example", v)
			}
		})
	}
	if !maps.Equal(before, snapshot(t, root)) {
		t.Fatal("queries changed examples")
	}
}

func TestExampleReview(t *testing.T) {
	root := exampleTree(t)
	editor := filepath.Join(root, "team")
	task := filepath.Join(editor, "task/first-review")
	docs := filepath.Join(task, "docs")
	t.Chdir(docs)
	before := snapshot(t, root)
	view := result[workspace.View](t)
	full := result[workspace.Detail](t, "task", "show")
	hand := result[workspace.Detail](t, "task", "show", "--handoff")
	if view.Task == nil || view.Task.ID != "first-review" || view.Task.Status != "review" || !slices.Contains(view.Rules, "task/first-review/AGENTS.md") || !slices.Contains(view.Entries, "skills/") || !slices.Contains(view.Entries, "domains/publishing/AGENTS.md") || !slices.Contains(view.Entries, "domains/research/AGENTS.md") {
		t.Fatal(view)
	}
	if full.Body != fixtureText(t, "../TASK.md") || full.Revision == "" || view.Revision != full.Revision || hand.Revision != full.Revision || view.Authorization != hand.Authorization || !strings.Contains(hand.Authorization, "不得发布") || !strings.Contains(view.Current, "draft.md") || view.Current != hand.Current || !strings.Contains(hand.Goal, "比例") {
		t.Fatal(view, hand)
	}
	if !maps.Equal(before, snapshot(t, root)) {
		t.Fatal("read changed data")
	}
	// An incomplete progress summary is acceptable only with a warning and intact source.
	progress := "- 已核对\n  - 口径待确认"
	writeFixture(t, "../TASK.md", strings.Split(full.Body, "## 本轮工作")[0]+"## 本轮工作\n"+progress+"\n")
	hand = result[workspace.Detail](t, "task", "show", "--handoff")
	if hand.Authorization != view.Authorization || !strings.Contains(result[workspace.Detail](t, "task", "show").Body, progress) {
		t.Fatal(hand)
	}
	if hand.Current != progress {
		if len(hand.Warnings) == 0 {
			t.Fatal("missing warning")
		}
		t.Log("OBSERVE: nested progress needs the original card")
	}
	gitAt(t, docs, "init", "-q")
	invokeWK(t, 1)
	if result[workspace.View](t, "--root", editor).Scope != "workspace" {
		t.Fatal("explicit root ignored")
	}
}

func TestExampleTemplate(t *testing.T) {
	for _, kind := range []string{"future", "inline", "protected", "escape"} {
		t.Run(kind, func(t *testing.T) {
			root := exampleTree(t)
			t.Chdir(filepath.Join(root, "team"))
			const src = "templates/task/article/"
			card := fixtureText(t, src+"TASK.md")
			switch kind {
			case "protected":
				writeFixture(t, "workspace-kit.local.json", `{"exclude":["brief.md"]}`)
			case "escape":
				writeFixture(t, src+"directories.txt", "../../side\n")
			case "future":
				card += "\n[结论](docs/final.md)\n"
			case "inline":
				card += "\nExample: \x60[report](docs/later.md)\x60\n"
			}
			writeFixture(t, src+"TASK.md", card)
			writeFixture(t, src+"AGENTS.md", "提交给编辑审阅")
			writeFixture(t, src+"docs/brief.md", "提纲 <task-id>")
			args := []string{"task", "new", "summer", "--kind", "article"}
			if kind == "protected" || kind == "escape" {
				rejectUnchanged(t, root, args...)
				invokeWK(t, 1, "check")
				return
			}
			before := snapshot(t, root)
			if result[workspace.Template](t, "task", "templates", "article").Source != "templates/task/article" || !maps.Equal(before, snapshot(t, root)) {
				t.Fatal("preview")
			}
			invokeWK(t, 0, args...)
			if fixtureText(t, "task/summer/docs/brief.md") != "提纲 summer" || !strings.Contains(fixtureText(t, "task/summer/AGENTS.md"), "编辑审阅") {
				t.Fatal("template material missing")
			}
			v := result[workspace.Validation](t, "check")
			if kind == "future" {
				if !v.OK || len(v.Findings) != 1 || v.Findings[0].Level != "warning" || v.Findings[0].Path != "task/summer/docs/final.md" {
					t.Fatal(v)
				}
				writeFixture(t, "task/summer/docs/final.md", "ready")
			}
			if v := result[workspace.Validation](t, "check"); !v.OK || len(v.Findings) > 0 {
				t.Fatal(v)
			}
		})
	}
}

func TestExampleBatch(t *testing.T) {
	root := exampleTree(t)
	t.Chdir(filepath.Join(root, "team"))
	var want []string
	for i := range 200 {
		id := fmt.Sprintf("case-%03d", i)
		status := "blocked"
		if i%2 == 1 {
			status = "active"
			want = append(want, id)
		}
		writeFixture(t, "task/"+id+"/TASK.md", "# "+id+"\n- Kind: dev\n- Status: "+status+"\n- Parent: first-review\n")
		writeFixture(t, "task/"+id+"/AGENTS.md", "Read TASK.md")
	}
	before := snapshot(t, root)
	all := result[[]workspace.Task](t, "task", "list")
	rows := result[[]workspace.Task](t, "task", "list", "--parent", "first-review", "--status", "active", "--kind", "dev", "--query", "CASE")
	var got []string
	for _, r := range rows {
		got = append(got, r.ID)
	}
	slices.Sort(got)
	if len(all) != 203 || !slices.Equal(want, got) {
		t.Fatalf("total=%d, filtered=%v", len(all), got)
	}
	invokeWK(t, 0, "check")
	if !maps.Equal(before, snapshot(t, root)) {
		t.Fatal("inventory changed files")
	}
}

func TestExampleLinks(t *testing.T) {
	root := exampleTree(t)
	t.Chdir(filepath.Join(root, "organization/company-root"))
	invokeWK(t, 0, "workspace", "link", "notes", "../../minimal")
	for _, tc := range []struct{ path, state string }{{"../../minimal", "verified"}, {"../../team", "mismatch"}, {"../missing", "unavailable"}} {
		writeFixture(t, "workspace-kit.local.json", fmt.Sprintf(`{"links":{"notes":%q}}`, tc.path))
		links := result[[]workspace.LinkedWorkspace](t, "workspace", "list")
		if len(links) != 4 || !slices.ContainsFunc(links, func(l workspace.LinkedWorkspace) bool { return l.Name == "notes" && l.Mapped && l.State == tc.state }) {
			t.Fatal(links)
		}
		if tc.state != "verified" {
			invokeWK(t, 1, "check")
		}
	}
	writeFixture(t, "workspace-kit.local.json", `{"exclude":["local-*"]}`)
	invokeWK(t, 0, "workspace", "unlink", "notes")
	if len(result[[]workspace.LinkedWorkspace](t, "workspace", "list")) != 3 {
		t.Fatal("unlink")
	}
	for _, id := range []string{"private", "tmp-one", "local-only"} {
		rejectUnchanged(t, root, "task", "new", id)
		writeFixture(t, "task/"+id+"/TASK.md", "# Secret\n- Kind: general\n- Status: planned\n")
		writeFixture(t, "task/"+id+"/AGENTS.md", "private")
		rejectUnchanged(t, root, "task", "show", id)
	}
	if len(result[[]workspace.Task](t, "task", "list")) != 2 {
		t.Fatal("protected task leaked")
	}
	invokeWK(t, 0, "repo", "add", "api", "fixture/api")
	rejectUnchanged(t, root, "repo", "remove", "api")
}

func TestExampleEdits(t *testing.T) {
	root := exampleTree(t)
	t.Chdir(filepath.Join(root, "team"))
	for _, opt := range []string{"--domain", "--parent", "--repos", "--task-copies", "--kind"} {
		rejectUnchanged(t, root, "task", "new", "bad", opt, "missing")
	}
	invokeWK(t, 0, "task", "new", "audit", "--owner", "Ada")
	invokeWK(t, 0, "task", "update", "audit", "--parent", "first-review", "--domain", "research", "--related", "publishing")
	for _, status := range []string{"active", "blocked", "review", "done"} {
		invokeWK(t, 0, "task", "update", "audit", "--status", status)
		rows := result[[]workspace.Task](t, "task", "list", "--domain", "publishing", "--parent", "first-review", "--status", status, "--query", "AUD")
		if len(rows) != 1 || rows[0].Owner != "Ada" || rows[0].Domain != "research" || rows[0].Status != status || !slices.Equal(rows[0].Related, []string{"publishing"}) {
			t.Fatal(rows)
		}
	}
	rejectUnchanged(t, root, "task", "update", "audit", "--status", "shipped")
	const file = "task/audit/TASK.md"
	const body = "\ufeff# Example\r\n- 类型：general\r\n<!--\r\n- 当前状态：已完成\r\n-->\r\n- 当前状态：计划中\r\n## 记录\r\n- 当前状态：受阻\r\n[review](../first-review/TASK.md)\r\n"
	writeFixture(t, file, body)
	invokeWK(t, 0, "task", "update", "audit", "--status", "active")
	if fixtureText(t, file) != strings.Replace(body, "计划中", "进行中", 1) {
		t.Fatal("changed unrelated bytes")
	}
	hand := result[workspace.Detail](t, "task", "show", "audit", "--handoff")
	if hand.Task.ParentID != "" || hand.Authorization != "" || !slices.Contains(hand.Related, "../first-review/TASK.md") {
		t.Fatal(hand)
	}
	for _, extra := range []string{"- Status: active", "    - Task Copies: web"} {
		writeFixture(t, file, "# Audit\n- Kind: dev\n- Status: planned\n"+extra+"\n## Note\n")
		rejectUnchanged(t, root, "task", "update", "audit", "--status", "active")
	}
}

func TestExampleRepoReferences(t *testing.T) {
	for _, source := range []string{"template", "protected", "active", "archive"} {
		t.Run(source, func(t *testing.T) {
			root := exampleTree(t)
			t.Chdir(filepath.Join(root, "minimal"))
			invokeWK(t, 0, "repo", "add", "client", "orchard/client")
			switch source {
			case "template", "protected":
				writeFixture(t, "templates/task/release/TASK.md", "# Release <task-id>\n- Status: planned\n- Repos: client\n- Task Copies: client\n")
				if source == "protected" {
					writeFixture(t, "workspace-kit.local.json", `{"exclude":["release"]}`)
				}
			case "active", "archive":
				invokeWK(t, 0, "task", "new", "plan", "--repos", "client")
				if source == "archive" {
					invokeWK(t, 0, "task", "archive", "plan")
				}
			}
			rejectUnchanged(t, root, "repo", "remove", "client")
			if source == "template" {
				invokeWK(t, 0, "task", "new", "probe", "--kind", "release")
			}
			if source == "archive" {
				invokeWK(t, 0, "task", "restore", "plan")
				invokeWK(t, 0, "task", "update", "plan", "--repos", "")
				invokeWK(t, 0, "repo", "remove", "client")
				invokeWK(t, 0, "check")
			}
		})
	}
}

func TestExampleAppCheckout(t *testing.T) {
	root := exampleTree(t)
	app := filepath.Join(root, "organization/app-workspace")
	t.Chdir(app)
	repo := filepath.Join(root, "mirror")
	writeFixture(t, filepath.Join(repo, "tracked"), "keep")
	gitAt(t, repo, "init", "-q", "-b", "main")
	gitAt(t, repo, "commit", "--allow-empty", "-qm", "base")
	gitAt(t, repo, "remote", "add", "origin", "https://example.invalid/other/client.git")
	writeFixture(t, "workspace-kit.local.json", `{"repositories":{"client":"../../mirror"}}`)
	if rows := result[[]workspace.Repository](t, "repo", "status"); len(rows) != 1 || rows[0].State != "unavailable" || !rows[0].Mapped {
		t.Fatal(rows)
	}
	gitAt(t, repo, "remote", "set-url", "origin", "https://example.invalid/orchard/client.git")
	gitAt(t, repo, "add", "tracked")
	gitAt(t, repo, "commit", "-qm", "ready")
	if !samePath(t, result[string](t, "repo", "path", "client"), repo) {
		t.Fatal("mapping ignored")
	}
	if rows := result[[]workspace.Repository](t, "repo", "status"); len(rows) != 1 || rows[0].State != "clean" {
		t.Fatal(rows)
	}
	for _, id := range []string{"resize", "contrast"} {
		rows := result[[]workspace.Repository](t, "repo", "status", "--task", id)
		if len(rows) != 1 || !rows[0].TaskCopy || rows[0].Path != "" || rows[0].State != "unavailable" {
			t.Fatal(rows)
		}
		invokeWK(t, 1, "repo", "path", "client", "--task", id)
		invokeWK(t, 1, "task", "archive", id)
	}
	invokeWK(t, 1, "check", "--git")
}

func TestExampleMappedRepository(t *testing.T) {
	root := exampleTree(t)
	t.Chdir(filepath.Join(root, "minimal"))
	invokeWK(t, 0, "repo", "add", "sdk", "fixture/sdk")
	repo := filepath.Join(root, "mirror")
	writeFixture(t, filepath.Join(repo, "notes"), "keep")
	gitAt(t, repo, "init", "-q", "-b", "main")
	gitAt(t, repo, "remote", "add", "origin", "https://example.invalid/fixture/sdk.git")
	gitAt(t, repo, "commit", "--allow-empty", "-qm", "base")
	writeFixture(t, "workspace-kit.local.json", `{"repositories":{"sdk":"../mirror"}}`)
	invokeWK(t, 0, "check", "--git")
	rejectUnchanged(t, root, "repo", "remove", "sdk")
	writeFixture(t, "workspace-kit.local.json", "{}")
	before := snapshot(t, repo)
	invokeWK(t, 0, "repo", "remove", "sdk")
	if len(result[[]workspace.Repository](t, "repo", "list")) != 0 || !maps.Equal(before, snapshot(t, repo)) {
		t.Fatal("removing registration changed checkout")
	}
}

func TestSameTaskIDDifferentWorkspaces(t *testing.T) {
	root := exampleTree(t)
	zh, en := filepath.Join(root, "team"), filepath.Join(root, "team-en")
	// Identical files even have identical revisions. Selecting by ID or revision
	// alone would make both targets indistinguishable.
	const task = "task/first-review"
	writeFixture(t, filepath.Join(en, task, "TASK.md"), fixtureText(t, filepath.Join(zh, task, "TASK.md")))
	before := snapshot(t, en)
	t.Chdir(filepath.Join(en, task, "docs"))
	other := result[workspace.Detail](t, "task", "show")
	t.Chdir(filepath.Join(zh, task, "docs"))
	local := result[workspace.Detail](t, "task", "show")
	if local.Revision != other.Revision || !samePath(t, local.Root, zh) || !samePath(t, other.Root, en) {
		t.Fatal("ambiguous fixture")
	}
	invokeWK(t, 0, "task", "update", "--if-match", local.Revision, "--owner", "Lin")
	if result[workspace.Detail](t, "task", "show").Task.Owner != "Lin" || !maps.Equal(before, snapshot(t, en)) {
		t.Fatal("update crossed workspace boundary")
	}
	t.Chdir(zh)
	invokeWK(t, 0, "task", "archive", "first-review")
	if !maps.Equal(before, snapshot(t, en)) {
		t.Fatal("archive crossed workspace boundary")
	}
	t.Chdir(filepath.Join(en, task, "docs"))
	if got := result[workspace.Detail](t, "task", "show"); got.Revision != other.Revision || got.Task.Owner != "" {
		t.Fatal(got)
	}
}

func TestTemplateOutputChecks(t *testing.T) {
	const src = "templates/task/article"
	for _, bad := range []string{"docs", "repos", "test", "local", "output", "repo", "repos/extra", "excluded", "generated"} {
		t.Run(bad, func(t *testing.T) {
			root := exampleTree(t)
			t.Chdir(filepath.Join(root, "team"))
			dirs := src + "/directories.txt"
			writeFixture(t, dirs, "")
			switch bad {
			case "excluded":
				writeFixture(t, dirs, "docs/private\n")
				writeFixture(t, "workspace-kit.local.json", `{"exclude":["private"]}`)
			case "generated":
				writeFixture(t, dirs, "local/cache\n")
				writeFixture(t, "workspace-kit.local.json", `{"exclude":[".gitignore"]}`)
			case "repos/extra":
				writeFixture(t, dirs, "repos/extra/src\n")
			default:
				writeFixture(t, src+"/"+bad, "file")
			}
			before := snapshot(t, root)
			expectFinding(t, "error", "template.invalid", src)
			invokeWK(t, 1, "task", "templates", "article", "--json")
			invokeWK(t, 1, "task", "new", "review", "--kind", "article")
			if !maps.Equal(before, snapshot(t, root)) {
				t.Fatal("invalid template caused writes")
			}
		})
	}
	t.Run("builtin", func(t *testing.T) {
		root := exampleTree(t)
		t.Chdir(filepath.Join(root, "minimal"))
		writeFixture(t, "workspace-kit.local.json", `{"exclude":["local"]}`)
		if v := result[workspace.Validation](t, "check"); len(v.Findings) != 0 {
			t.Fatal(v)
		}
		rejectUnchanged(t, root, "task", "templates", "dev")
		rejectUnchanged(t, root, "task", "new", "review", "--kind", "dev")
	})
	for _, team := range []string{"team", "team-en"} {
		t.Run(team, func(t *testing.T) {
			t.Chdir(filepath.Join(exampleTree(t), team))
			guide := fixtureText(t, src+"/AGENTS.md")
			preview := result[workspace.Template](t, "task", "templates", "article")
			if !strings.Contains(preview.Instructions, guide) || !slices.Contains(preview.Dirs, "local") {
				t.Fatal(preview)
			}
			invokeWK(t, 0, "task", "new", "review", "--kind", "article")
			if !strings.Contains(fixtureText(t, "task/review/AGENTS.md"), guide) || fixtureText(t, "task/review/local/.gitignore") != "*\n" {
				t.Fatal("task does not match its template")
			}
			if got := result[workspace.Validation](t, "check"); len(got.Findings) != 0 {
				t.Fatal(got)
			}
		})
	}
}
