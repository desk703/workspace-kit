package main

import (
	"bytes"
	"context"
	"encoding/json"
	"os"
	"os/exec"
	"path/filepath"
	"strings"
	"testing"
	"time"

	"github.com/desk703/workspace-kit/internal/workspace"
)

// All CLI scenarios use the same assertions in process and against a build.
// Only the test executable reads these variables, never the shipped CLI.
func execute(t *testing.T, args []string, out, stderr *bytes.Buffer) int {
	t.Helper()
	binary := os.Getenv("WK_TEST_BINARY")
	if binary == "" {
		return run(args, out, stderr)
	}
	ctx, cancel := context.WithTimeout(t.Context(), 30*time.Second)
	defer cancel()
	cmd := exec.CommandContext(ctx, binary, args...)
	cmd.Stdout, cmd.Stderr = out, stderr
	err := cmd.Run()
	if err == nil {
		return 0
	}
	if e, ok := err.(*exec.ExitError); ok && e.Exited() {
		return e.ExitCode()
	}
	t.Fatalf("wk %q: %v", args, err)
	return -1
}

func invokeWK(t *testing.T, want int, args ...string) (string, string) {
	t.Helper()
	var out, stderr bytes.Buffer
	if rc := execute(t, args, &out, &stderr); rc != want || (rc == 0 && stderr.Len() != 0) || (rc != 0 && stderr.Len() == 0 && out.Len() == 0) {
		t.Fatalf("%v: exit %d, stdout %q, stderr %q", args, rc, out.String(), stderr.String())
	}
	if strings.Contains(out.String()+stderr.String(), "%!") {
		t.Fatalf("bad format: %s %s", out.String(), stderr.String())
	}
	return out.String(), stderr.String()
}

// Run the test executable as a portable helper with a literal argument.
func TestCheckHelper(t *testing.T) {
	if os.Args[len(os.Args)-1] == "fixture-failure" {
		os.Stderr.WriteString("fixture diagnostic\n")
		os.Exit(23)
	}
	if len(os.Args) < 2 || os.Args[len(os.Args)-1] != "hello ; $world" {
		return
	}
	if err := os.WriteFile("called", []byte("yes"), 0600); err != nil {
		t.Fatal(err)
	}
}
func TestExplicitRun(t *testing.T) {
	dir := t.TempDir()
	exe, err := os.Executable()
	if err != nil {
		t.Fatal(err)
	}
	invokeWK(t, 0, "workspace", "init", "--root", dir)
	helper := func(description, arg string) map[string]any {
		return map[string]any{"description": description, "command": []string{exe, "-test.run=^TestCheckHelper$", "--", arg}}
	}
	cfg, err := json.Marshal(map[string]any{
		"schemaVersion": 2, "id": "test", "name": "test",
		"checks": map[string]any{
			"failure": helper("negative", "fixture-failure"),
			"sample":  helper("test", "hello ; $world"),
		},
	})
	if err != nil {
		t.Fatal(err)
	}
	if err := os.WriteFile(filepath.Join(dir, "workspace-kit.json"), cfg, 0644); err != nil {
		t.Fatal(err)
	}
	if checks := result[map[string]string](t, "check", "list", "--root", dir); len(checks) != 2 || checks["failure"] != "negative" || checks["sample"] != "test" {
		t.Fatal(checks)
	}
	invokeWK(t, 1, "check", "run", "unknown", "--root", dir)
	_, diag := invokeWK(t, 23, "check", "run", "failure", "--root", dir)
	if !strings.Contains(diag, "fixture diagnostic") {
		t.Fatal(diag)
	}
	for _, args := range [][]string{{}, {"check"}, {"check", "list"}, {"check", "run", "sample"}} {
		var out, stderr bytes.Buffer
		if code := execute(t, append(args, "--root", dir), &out, &stderr); code != 0 {
			t.Fatal(code, stderr.String())
		}
		if len(args) == 2 && out.String() != "failure negative\nsample test\n" {
			t.Fatal(out.String())
		}
		_, err := os.Stat(filepath.Join(dir, "called"))
		if (err == nil) != (len(args) == 3) {
			t.Fatalf("%v: %v", args, err)
		}
	}
}

func testVersion() string {
	if os.Getenv("WK_TEST_BINARY") != "" && os.Getenv("WK_TEST_VERSION") != "" {
		return os.Getenv("WK_TEST_VERSION")
	}
	return version
}

// A real second process cannot share an in-memory lock. Both writers start from
// the same revision. Either a busy lock or a stale revision must stop the loser.
func TestConcurrentCLIUpdates(t *testing.T) {
	binary := os.Getenv("WK_TEST_BINARY")
	if binary == "" {
		binary = filepath.Join(t.TempDir(), "wk.exe")
		if out, err := exec.CommandContext(t.Context(), "go", "build", "-o", binary, ".").CombinedOutput(); err != nil {
			t.Fatalf("build wk: %v %s", err, out)
		}
	}
	root := filepath.Join(exampleTree(t), "team")
	t.Chdir(filepath.Join(root, "task/first-review/docs"))
	original := result[workspace.Detail](t, "task", "show")
	if original.Revision == "" {
		t.Fatal("missing revision")
	}
	expected := map[string]string{}
	for _, owner := range []string{"Ada", "Lin"} {
		expected[owner] = result[workspace.Detail](t, "task", "update", "--owner", owner, "--dry-run").Body
	}
	start := make(chan struct{})
	type attempt struct {
		owner string
		out   []byte
		err   error
	}
	done := make(chan attempt, 2)
	ctx, cancel := context.WithTimeout(t.Context(), 30*time.Second)
	defer cancel()
	for owner := range expected {
		cmd := exec.CommandContext(ctx, binary, "--lang", "en", "task", "update", "--owner", owner, "--if-match", original.Revision)
		go func() {
			<-start
			out, err := cmd.CombinedOutput()
			done <- attempt{owner, out, err}
		}()
	}
	close(start)
	winner, loser := <-done, <-done
	if winner.err != nil {
		winner, loser = loser, winner
	}
	exit, ok := loser.err.(*exec.ExitError)
	if winner.err != nil || !ok || exit.ExitCode() != 1 || (!bytes.Contains(loser.out, []byte("stale revision")) && !bytes.Contains(loser.out, []byte(".wk-write.lock"))) {
		t.Fatalf("expected a single commit and a conflict: %v %s / %v %s", winner.err, winner.out, loser.err, loser.out)
	}
	current := result[workspace.Detail](t, "task", "show")
	if current.Revision == original.Revision || current.Task.Owner != winner.owner || current.Body != expected[winner.owner] {
		t.Fatal(current)
	}
	rejectUnchanged(t, root, "task", "update", "--owner", loser.owner, "--if-match", original.Revision)
	invokeWK(t, 0, "task", "update", "--owner", loser.owner, "--if-match", current.Revision)
}
