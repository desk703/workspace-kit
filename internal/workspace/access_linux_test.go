package workspace

import (
	"errors"
	"path/filepath"
	"syscall"
	"testing"
)

// Watch the protected directories as well as their files. Redacting the
// result after opening an excluded entry would still produce IN_OPEN.
func TestNoProtectedOpens(t *testing.T) {
	dir := t.TempDir()
	openTemp(t, dir)
	put(t, dir, configFile, `{"schemaVersion":2,"id":"test","name":"Studio","exclude":["tmp*","private"],"repositories":{"app":"team/app"}}`)
	put(t, dir, localFile, `{"exclude":["restricted"],"repositories":{"app":"private/app"}}`)
	w := openTemp(t, dir)
	makeTask(t, w, "visible", "general", Change{})
	makeTask(t, w, "old", "general", Change{})
	_, err := w.Move("old", false)
	must(t, err)
	put(t, dir, "templates/task/brief/TASK.md", "# Brief\n- Status: planned\n")
	put(t, dir, "skills/demo/SKILL.md", "---\ndescription: test\n---")
	put(t, dir, "tools/example/AGENTS.md", "---\ndescription: test\n---")
	fd, err := syscall.InotifyInit1(syscall.IN_NONBLOCK | syscall.IN_CLOEXEC)
	must(t, err)
	defer syscall.Close(fd)
	for _, p := range []string{"task/tmp-x/TASK.md", "domains/restricted/AGENTS.md", "templates/task/private/TASK.md", "templates/task/brief/restricted/input", "private/app/.git", "task/visible/private/notes", "archive/old/restricted/notes", "skills/tmp-test/SKILL.md", "tools/restricted/AGENTS.md", "local/session", "local/private/state", "skills/demo/scripts/helper", "tools/example/src/program"} {
		put(t, dir, p, "protected")
		for _, name := range []string{filepath.Dir(p), p} {
			_, err = syscall.InotifyAddWatch(fd, filepath.Join(dir, name), syscall.IN_OPEN)
			must(t, err)
		}
	}
	w.Find("", "")
	_, err = w.View(".")
	must(t, err)
	_, err = w.View("task/visible")
	must(t, err)
	inv, err := w.Inventory(Filter{})
	must(t, err)
	if !inv.Protected || len(inv.Tasks) != 1 {
		t.Fatal(inv)
	}
	if _, err = w.Detail("tmp-x", true, false); !errors.Is(err, errExcluded) {
		t.Fatal(err)
	}
	if _, err = w.Template("brief"); !errors.Is(err, errExcluded) {
		t.Fatal(err)
	}
	if w.Validate(true).OK {
		t.Fatal("inaccessible checkout and template passed")
	}
	for _, move := range []struct {
		id      string
		restore bool
	}{{"visible", false}, {"old", true}} {
		if _, err = w.Move(move.id, move.restore); !errors.Is(err, errExcluded) {
			t.Fatal(err)
		}
		if _, _, err = w.card(move.id, move.restore); err != nil {
			t.Fatal(err)
		}
	}
	buf := make([]byte, 4096)
	if n, err := syscall.Read(fd, buf); err != syscall.EAGAIN {
		t.Fatalf("protected open events: %d bytes, %v", n, err)
	}
	// Positive control: the watcher must see a read of a visible card.
	_, err = syscall.InotifyAddWatch(fd, filepath.Join(dir, "task/visible/TASK.md"), syscall.IN_OPEN)
	must(t, err)
	_, _, err = w.card("visible", false)
	must(t, err)
	if n, err := syscall.Read(fd, buf); err != nil || n == 0 {
		t.Fatalf("missing control event: %d %v", n, err)
	}
}

// Checking paths is fine. Startup must not read guides outside the preview,
// tool sources or local data, even when many capabilities are installed.
func TestPreviewReadsOnlySelectedGuides(t *testing.T) {
	dir := t.TempDir()
	w := openTemp(t, dir)
	put(t, dir, "domains/research/AGENTS.md", "Research")
	makeTask(t, w, "plan", "general", Change{})
	for _, id := range []string{"a", "b", "c", "d", "e", "f", "g"} {
		put(t, dir, "skills/"+id+"/SKILL.md", "Brief")
	}
	fd, err := syscall.InotifyInit1(syscall.IN_NONBLOCK | syscall.IN_CLOEXEC)
	must(t, err)
	defer syscall.Close(fd)
	for _, p := range []string{"domains/research/AGENTS.md", "skills/g/SKILL.md", "tools/research-log/AGENTS.md", "tools/research-log/src/main", "local/session", "skills/a/scripts/helper"} {
		put(t, dir, p, "not for this task")
		_, err = syscall.InotifyAddWatch(fd, filepath.Join(dir, p), syscall.IN_OPEN)
		must(t, err)
	}
	v, err := w.View("task/plan")
	must(t, err)
	if len(v.Capabilities) != 6 || !v.MoreCapabilities {
		t.Fatal(v)
	}
	buf := make([]byte, 4096)
	if n, err := syscall.Read(fd, buf); err != syscall.EAGAIN {
		t.Fatalf("unexpected open events %d: %v", n, err)
	}
	if !w.Check().OK {
		t.Fatal("structure check failed")
	}
	if n, err := syscall.Read(fd, buf); n == 0 || err != nil {
		t.Fatalf("missing explicit validation event %d: %v", n, err)
	}
}
