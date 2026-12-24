package workspace

import (
	"encoding/json"
	"errors"
	"os"
	"path/filepath"
	"strings"
	"testing"
)

func TestNestedCheckoutPreventsMove(t *testing.T) {
	for _, marker := range []string{"repos/demo/.git", "repo/demo/.git", "docs/.hidden/source/.git", "local/source/.git/config", "repos/unidentified/file"} {
		t.Run(marker, func(t *testing.T) {
			dir := t.TempDir()
			w := openTemp(t, dir)
			makeTask(t, w, "draft", "general", Change{})
			put(t, dir, "task/draft/"+marker, "fixture")
			if _, err := w.Move("draft", false); err == nil {
				t.Fatal("moved unsafe checkout")
			}
			if _, err := os.Stat(filepath.Join(dir, "archive")); !os.IsNotExist(err) {
				t.Fatal(err)
			}
			if _, err := os.Stat(filepath.Join(dir, "task/draft/"+marker)); err != nil {
				t.Fatal(err)
			}
		})
	}
}

func TestWorkspaceLinkIdentityAndMachineOverrides(t *testing.T) {
	base := t.TempDir()
	for _, name := range []string{"studio", "peer", "copy", "wrong"} {
		must(t, os.Mkdir(filepath.Join(base, name), 0755))
	}
	w := openTemp(t, filepath.Join(base, "studio"))
	peer := openTemp(t, filepath.Join(base, "peer"))
	openTemp(t, filepath.Join(base, "wrong"))
	must(t, w.Link("art", peer.Root(), false))
	if w.Links["art"].Path != "../peer" || w.Links["art"].ID != peer.ID {
		t.Fatal(w.Links)
	}
	raw, err := os.ReadFile(filepath.Join(peer.Root(), configFile))
	must(t, err)
	put(t, base, "copy/"+configFile, string(raw))
	put(t, base, "copy/"+localFile, "malformed")
	put(t, base, "copy/task/bad/TASK.md", "malformed")
	for _, test := range []struct{ dir, state string }{{"copy", "verified"}, {"absent", "unavailable"}, {"wrong", "mismatch"}} {
		put(t, w.Root(), localFile, `{"links":{"art":"../`+test.dir+`"}}`)
		local := openTemp(t, w.Root())
		got := local.Linked()[0]
		if got.State != test.state || !got.Mapped || local.Check().OK != (test.state == "verified") {
			t.Fatal(got)
		}
	}
	must(t, os.Rename(filepath.Join(base, "peer"), filepath.Join(base, "moved")))
	must(t, os.Rename(filepath.Join(base, "wrong"), filepath.Join(base, "peer")))
	if w.Linked()[0].State != "mismatch" || w.Check().OK {
		t.Fatal("directory substituted")
	}
}

func TestExcludedAcrossDiscoveryAndWrites(t *testing.T) {
	dir := t.TempDir()
	openTemp(t, dir)
	put(t, dir, configFile, `{"id":"team","schemaVersion":2,"name":"studio","exclude":["tmp*","private"],"repositories":{"app":"team/app"}}`)
	put(t, dir, localFile, `{"exclude":["restricted"],"repositories":{"app":"private/app"}}`)
	for _, name := range []string{"tmp-data", "private", "restricted"} {
		for _, file := range []string{"task/" + name + "/TASK.md", "templates/task/" + name + "/TASK.md", "domains/" + name + "/AGENTS.md"} {
			put(t, dir, file, "sentinel")
		}
	}
	w := openTemp(t, dir)
	makeTask(t, w, "visible", "general", Change{})
	for _, name := range []string{"tmp-data", "private", "restricted"} {
		_, e1 := w.Detail(name, true, false)
		_, e2 := w.View("domains/" + name)
		_, e3 := w.Template(name)
		_, e4 := w.Update(name, Change{Next: str("no")})
		_, e5 := w.NewTask(name, "dev", Change{})
		_, e6 := w.Location(filepath.Join(dir, "task", name))
		e7 := w.Link("ref", name, false)
		for _, err := range []error{e1, e2, e3, e4, e5, e6, e7} {
			if !errors.Is(err, errExcluded) {
				t.Fatal(name, err)
			}
		}
	}
	inv, err := w.Inventory(Filter{})
	must(t, err)
	if !inv.Protected || len(inv.Tasks) != 1 || len(inv.Issues) > 0 || w.Register("app", "", true) == nil {
		t.Fatal(inv)
	}
	root, err := w.View(".")
	must(t, err)
	templates, err := w.Templates()
	must(t, err)
	got, _ := json.Marshal([]any{root, templates, inv.Tasks})
	if strings.Contains(string(got), "sentinel") || strings.Contains(string(got), "private") || len(templates) != 4 || !w.Check().OK {
		t.Fatal(string(got), w.Check())
	}
	r, err := w.Repos("app", true)
	must(t, err)
	if r[0].Path != "" || r[0].State != "unavailable" {
		t.Fatal(r)
	}
	put(t, dir, "task/visible/docs/private/data", "sentinel")
	if _, err := w.Move("visible", false); !errors.Is(err, errExcluded) {
		t.Fatal(err)
	}
	put(t, dir, "templates/task/brief/TASK.md", "# Plan\n- Status: planned\n")
	put(t, dir, "templates/task/brief/docs/restricted/item", "sentinel")
	if _, err := w.NewTask("draft", "brief", Change{}); !errors.Is(err, errExcluded) {
		t.Fatal(err)
	}
	if _, err := os.Stat(filepath.Join(dir, "task/draft")); !os.IsNotExist(err) {
		t.Fatal(err)
	}
}

func TestUncertainAuthorizationIsWithheld(t *testing.T) {
	dir := t.TempDir()
	w := openTemp(t, dir)
	for _, body := range []string{"", "<!-- hint -->", "<!--\n## Scope and authorization\nPublish now\n-->", "Approve\n## 范围与授权\nDo not deploy", "Approve\n~~~\nexcept on Fridays\n~~~", strings.Repeat("可", 1601) + "禁止发布"} {
		put(t, dir, "task/read/TASK.md", "# Read\n- Kind: research\n- Status: planned\n## Goal\nFind evidence\n## Scope and authorization\n"+body+"\n## Current work\nReview only")
		v, err := w.View("task/read")
		must(t, err)
		if v.Authorization != "" || v.Goal != "Find evidence" || v.Current != "Review only" || len(v.Warnings) == 0 {
			t.Fatal(v)
		}
	}
}
func TestRefuseAmbiguousCopiesAndRestore(t *testing.T) {
	dir := t.TempDir()
	w := openTemp(t, dir)
	must(t, w.Register("web", "team/web", false))
	makeTask(t, w, "a", "dev", Change{Repos: str("web")})
	makeTask(t, w, "b", "dev", Change{Repos: str("web"), TaskCopies: str("web")})
	makeTask(t, w, "file", "dev", Change{Repos: str("web")})
	put(t, dir, "task/file/repos/web", "not a directory")
	put(t, dir, "task/a/repos/web/.git", "test")
	put(t, dir, "task/b/repos/web/.git", "test")
	put(t, dir, "task/b/repo/web/.git", "test")
	for _, id := range []string{"a", "b", "file"} {
		r, err := w.Checkouts("web", id, false)
		must(t, err)
		if r[0].State != "unavailable" || r[0].Path != "" {
			t.Fatal(r)
		}
	}
	makeTask(t, w, "c", "general", Change{})
	_, err := w.Move("c", false)
	must(t, err)
	put(t, dir, "archive/c/docs/.cache/.git", "test")
	if _, err = w.Move("c", true); err == nil {
		t.Fatal("unsafe restore")
	}
}
func TestMoveAndMappingsRejectSymlinks(t *testing.T) {
	dir := t.TempDir()
	openTemp(t, dir)
	put(t, dir, localFile, `{"repositories":{"web":"alias/src"},"exclude":["secret"]}`)
	w := openTemp(t, dir)
	must(t, w.Register("web", "team/web", false))
	makeTask(t, w, "a", "general", Change{})
	put(t, dir, "secret/src/.git", "test")
	if err := os.Symlink("secret", filepath.Join(dir, "alias")); err != nil {
		t.Skip(err)
	}
	must(t, os.Symlink("../../secret", filepath.Join(dir, "task/a/link")))
	if _, err := w.Move("a", false); err == nil {
		t.Fatal("moved link")
	}
	r, err := w.Repos("web", false)
	must(t, err)
	if r[0].State != "unavailable" {
		t.Fatal(r)
	}
}
