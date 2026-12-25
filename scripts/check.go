//go:build ignore

// Run from the repository root with go run ./scripts/check.go.
package main

import (
	"flag"
	"fmt"
	"os"
	"os/exec"
	"path/filepath"
)

func run(name string, args ...string) error {
	cmd := exec.Command(name, args...)
	cmd.Stdout, cmd.Stderr = os.Stdout, os.Stderr
	if err := cmd.Run(); err != nil {
		return fmt.Errorf("%s: %w", cmd, err)
	}
	return nil
}
func verify(regression bool) error {
	for _, args := range [][]string{{"vet", "./..."}, {"test", "-count=1", "./..."}} {
		if err := run("go", args...); err != nil {
			return err
		}
	}
	dir, err := os.MkdirTemp("", "wk-check-")
	if err != nil {
		return err
	}
	defer os.RemoveAll(dir)
	exe := filepath.Join(dir, "wk.exe")
	if err := run("go", "build", "-o", exe, "./cmd/wk"); err != nil {
		return err
	}
	for _, sample := range []string{"minimal", "team", "team-en", "organization/company-root", "organization/app-workspace", "organization/design-workspace", "organization/content-workspace"} {
		root := filepath.Join("examples", sample)
		if err := run(exe, "--root", root, "--json"); err != nil {
			return err
		}
		if err := run(exe, "--root", root, "check"); err != nil {
			return err
		}
	}
	if regression {
		return run("python3", "-B", "tests/regression/run.py", exe, "--report", "tests/regression/.runs/latest.json")
	}
	return nil
}
func main() {
	regression := flag.Bool("regression", false, "also test the freshly built CLI against the regression workspaces")
	flag.Parse()
	if flag.NArg() != 0 {
		flag.Usage()
		os.Exit(2)
	}
	if err := verify(*regression); err != nil {
		fmt.Fprintln(os.Stderr, err)
		os.Exit(1)
	}
}
