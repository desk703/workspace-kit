package workspace

import (
	"errors"
	"io/fs"
	"os"
	"path/filepath"
	"strings"
	"testing"
)

func TestHeaderReadAndEditAgree(t *testing.T) {
	dir := t.TempDir()
	w := openTemp(t, dir)
	makeTask(t, w, "demo", "general", Change{})
	const file = "task/demo/TASK.md"
	const prefix = "\uFEFF# Demo\r\n- 类型：general\r\n"
	for _, fake := range []string{"    - Status: active", "- Status: active\r\n    - Task Copies: web", "\t- 当前状态：进行中", "<!--\r\n- Status: active\r\n-->", "<!--\n- Status: active"} {
		body := prefix + fake + "\r\n## Goal\r\nRead only."
		put(t, dir, file, body)
		if _, err := w.Detail("demo", true, false); err == nil {
			t.Errorf("accepted example field %q", fake)
		}
		for _, dry := range []bool{true, false} {
			if _, err := w.Update("demo", Change{Status: str("done"), DryRun: dry}); err == nil {
				t.Errorf("updated example %q", fake)
			}
		}
		if got, err := w.document(file); err != nil || got != body {
			t.Fatalf("source changed %q", got)
		}
	}
	const comment = "<!--\r\n- 当前状态：已完成\r\n## Example\r\n- Repos: hidden\r\n-->\r\n"
	const tail = "\r\n## Goal\r\n    - Status: active\r\n- Owner: unchanged\r\n"
	card := prefix + comment + "- 当前状态：计划中" + tail
	put(t, dir, file, card)
	d, err := w.Update("demo", Change{Status: str("active"), Owner: str("tester"), DryRun: true})
	must(t, err)
	want := prefix + comment + "- 当前状态：进行中\r\n- owner: tester" + tail
	if d.Body != want || d.Task.Status != "active" || len(d.Task.Repos) != 0 {
		t.Fatal(d)
	}
	_, err = w.Update("demo", Change{Status: str("active"), Owner: str("tester"), IfMatch: d.Revision})
	must(t, err)
	if got, err := w.document(file); err != nil || got != want {
		t.Fatal(got, err)
	}
}

func TestHeaderDoesNotLoseTaskCopies(t *testing.T) {
	dir := t.TempDir()
	w := openTemp(t, dir)
	must(t, w.Register("web", "team/web", false))
	makeTask(t, w, "demo", "dev", Change{})
	for _, example := range []string{"    ## Example", "\t## 示例", "<!--\n## Notes\n-->"} {
		put(t, dir, "task/demo/TASK.md", "# Demo\n- Kind: dev\n- Status: active\n- Repos: web\n\n"+example+"\n\n- Task Copies: web\n## Goal\nReview")
		r, err := w.Checkouts("web", "demo", false)
		must(t, err)
		if len(r) != 1 || !r[0].TaskCopy || r[0].State != "unavailable" || r[0].Path != "" {
			t.Fatalf("%q: %+v", example, r)
		}
		if _, err := w.Move("demo", false); err == nil {
			t.Fatal("lost copy requirement")
		}
	}
}

func TestTemplateProseAndHints(t *testing.T) {
	dir := t.TempDir()
	w := openTemp(t, dir)
	const base = "templates/task/brief/"
	const body = "# <task-id>\n- Status: planned\n## Instructions\nUse `[report](docs/final.md)` or `[fake](../other/TASK.md)`.\n[brief](docs/absent.md) [fixture](./test/data.txt#section) [write](output/next) [local](local/proof)\n[notes](docs/../other) [peer](../peer/TASK.md)\n    [example](docs/sample.md)\n"
	put(t, dir, base+"TASK.md", body)
	if v := w.Check(); !v.OK || len(v.Findings) > 0 {
		t.Fatal(v)
	}
	makeTask(t, w, "review", "brief", Change{})
	d, err := w.Detail("review", false, true)
	must(t, err)
	if len(d.Related) != 1 || d.Related[0] != "../peer/TASK.md" {
		t.Fatal(d.Related)
	}
	v := w.Check()
	if !v.OK || len(v.Findings) != 4 {
		t.Fatal(v)
	}
	for _, f := range v.Findings {
		if f.Level != "warning" || strings.Contains(f.Path, "final.md") || strings.Contains(f.Path, "sample.md") {
			t.Fatal(f)
		}
	}
	// A path used to create a directory is operational even when the same
	// spelling in Markdown was only text.
	put(t, dir, base+"directories.txt", "docs/../other")
	if _, err = w.NewTask("bad", "brief", Change{}); err == nil {
		t.Fatal("accepted unsafe path")
	}
	if _, err = w.root.Lstat("task/bad"); !errors.Is(err, fs.ErrNotExist) {
		t.Fatal(err)
	}
}

func TestRepoRemovalChecksEverySource(t *testing.T) {
	for _, source := range []string{"active", "archived", "local", "template", "multiple", "broken", "protected", "excluded-root", "excluded-card", "link"} {
		t.Run(source, func(t *testing.T) {
			dir := t.TempDir()
			w := openTemp(t, dir)
			must(t, w.Register("web", "team/web", false))
			const template = "templates/task/dev/TASK.md"
			const starter = "# Example\n- Status: planned\n"
			put(t, dir, template, starter+"- Repos: web\n- Task Copies: web\n")
			put(t, dir, "repos/web/note", "existing edits")
			ref := template
			switch source {
			case "active", "archived", "local":
				put(t, dir, template, starter)
				if source == "local" {
					put(t, dir, localFile, `{"repositories":{"web":"checkout"}}`)
					ref = localFile
					break
				}
				task := makeTask(t, w, "demo", "general", Change{Repos: str("web")})
				if source == "archived" {
					var err error
					task, err = w.Move("demo", false)
					must(t, err)
				}
				ref = task.Path
			case "multiple":
				put(t, dir, "templates/task/writing/TASK.md", starter+"- 仓库：web\n")
			case "broken":
				put(t, dir, template, "broken")
			case "protected":
				put(t, dir, localFile, `{"exclude":["dev"]}`)
			case "excluded-root":
				put(t, dir, localFile, `{"exclude":["templates"]}`)
			case "excluded-card":
				put(t, dir, localFile, `{"exclude":["TASK.md"]}`)
			case "link":
				put(t, dir, template, starter)
				if err := os.Symlink("dev", filepath.Join(dir, "templates/task/alias")); err != nil {
					t.Skip(err)
				}
			}
			read := func(name string) string {
				data, err := os.ReadFile(filepath.Join(dir, name))
				must(t, err)
				return string(data)
			}
			before, card := read(configFile), read(ref)
			err := w.Register("web", "", true)
			if err == nil {
				t.Fatal("removed despite unresolved reference")
			}
			if source == "protected" || strings.HasPrefix(source, "excluded-") {
				if !errors.Is(err, errExcluded) {
					t.Fatal(err)
				}
			} else if source != "link" && !strings.Contains(err.Error(), ref) {
				t.Fatal("missing source", ref, err)
			}
			if read(configFile) != before || read(ref) != card || read("repos/web/note") != "existing edits" {
				t.Fatal("changed while blocked")
			}
		})
	}
}

func TestRemoveOnlyAfterLastReferenceReleased(t *testing.T) {
	dir := t.TempDir()
	w := openTemp(t, dir)
	must(t, w.Register("web", "team/web", false))
	const starter = "# Demo\n- Status: planned\n"
	for _, kind := range []string{"dev", "brief"} {
		put(t, dir, "templates/task/"+kind+"/TASK.md", starter+"- Repos: web\n")
	}
	for _, kind := range []string{"dev", "brief"} {
		if err := w.Register("web", "", true); err == nil {
			t.Fatal("removed referenced registration")
		}
		put(t, dir, "templates/task/"+kind+"/TASK.md", starter+"## Notes\n- Repos: web\nDiscuss web.\n")
	}
	must(t, w.Register("web", "", true))
	if w.Repositories["web"] != "" || !w.Check().OK {
		t.Fatal(w.Check())
	}
}
