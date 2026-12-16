package main

import (
	"bytes"
	"encoding/json"
	"os"
	"path/filepath"
	"testing"
)

func TestIntegration(t *testing.T) {
	dir := t.TempDir()
	for _, args := range [][]string{{"prime"}, {"init"}, {"task", "new", "first"}, {"task", "list"}, {"inspect"}, {"version"}} {
		var out, stderr bytes.Buffer
		code := run(append(args, "--root", dir, "--json"), &out, &stderr)
		var obj map[string]any
		if code != 0 || stderr.Len() != 0 || json.Unmarshal(out.Bytes(), &obj) != nil || obj["schemaVersion"] != float64(1) {
			t.Fatalf("%v: %s %s", args, out.String(), stderr.String())
		}
		if args[0] == "prime" {
			if files, _ := os.ReadDir(dir); len(files) != 0 {
				t.Fatal("prime wrote to disk")
			}
		}
	}
	for _, args := range [][]string{{"task", "new", "first"}, {"check", "run", "absent"}, {"prime", "extra"}, {"init"}, {"unknown"}} {
		var out, stderr bytes.Buffer
		if run(append(args, "--root", dir), &out, &stderr) == 0 || out.Len() != 0 || stderr.Len() == 0 {
			t.Fatal(args)
		}
	}
}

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
	cfg, _ := json.Marshal(map[string]any{"schemaVersion": 1, "checks": map[string]any{"sample": map[string]any{
		"description": "test", "command": []string{exe, "-test.run=^TestCheckHelper$", "--", "hello ; $world"},
	}}})
	if err := os.WriteFile(filepath.Join(dir, "workspace-kit.json"), cfg, 0644); err != nil {
		t.Fatal(err)
	}
	for _, args := range [][]string{{"prime"}, {"inspect"}, {"check", "run", "sample"}} {
		var out, stderr bytes.Buffer
		if code := run(append(args, "--root", dir), &out, &stderr); code != 0 {
			t.Fatal(code, stderr.String())
		}
		_, err := os.Stat(filepath.Join(dir, "called"))
		if (err == nil) != (args[0] == "check") {
			t.Fatalf("%v: %v", args, err)
		}
	}
}

func TestExampleWorkflow(t *testing.T) {
	var out, stderr bytes.Buffer
	example := filepath.Join("..", "..", "examples", "team")
	if run([]string{"inspect", "--root", example, "--json"}, &out, &stderr) != 0 {
		t.Fatal(stderr.String())
	}
	var inv struct {
		Repositories map[string]string
		TaskTemplate string
		Exclude      []string
	}
	if err := json.Unmarshal(out.Bytes(), &inv); err != nil || inv.Repositories["editor"] != "repos/editor" || inv.TaskTemplate == "" || len(inv.Exclude) != 1 {
		t.Fatal(out.String(), err)
	}
}
