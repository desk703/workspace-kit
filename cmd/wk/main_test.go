package main

import (
	"bytes"
	"encoding/json"
	"os"
	"path/filepath"
	"testing"
)

// Run the test executable as a portable helper with a literal argument.
func TestCheckHelper(t *testing.T) {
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
	cfg, _ := json.Marshal(map[string]any{"schemaVersion": 2, "id": "test", "name": "test", "checks": map[string]any{"sample": map[string]any{
		"description": "test", "command": []string{exe, "-test.run=^TestCheckHelper$", "--", "hello ; $world"},
	}}})
	if err := os.WriteFile(filepath.Join(dir, "workspace-kit.json"), cfg, 0644); err != nil {
		t.Fatal(err)
	}
	if checks := result[map[string]string](t, "check", "list", "--root", dir); len(checks) != 1 || checks["sample"] != "test" {
		t.Fatal(checks)
	}
	for _, args := range [][]string{{}, {"check"}, {"check", "run", "sample"}} {
		var out, stderr bytes.Buffer
		if code := run(append(args, "--root", dir), &out, &stderr); code != 0 {
			t.Fatal(code, stderr.String())
		}
		_, err := os.Stat(filepath.Join(dir, "called"))
		if (err == nil) != (len(args) == 3) {
			t.Fatalf("%v: %v", args, err)
		}
	}
}
