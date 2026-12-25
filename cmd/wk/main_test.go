package main

import (
	"bytes"
	"encoding/json"
	"os"
	"path/filepath"
	"strings"
	"testing"
)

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
		if code := run(append(args, "--root", dir), &out, &stderr); code != 0 {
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
