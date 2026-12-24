//go:build ignore

// Run from the repository root with go run ./scripts/check.go.
package main

import (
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
func verify() error {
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
	return nil
}
func main() {
	if err := verify(); err != nil {
		fmt.Fprintln(os.Stderr, err)
		os.Exit(1)
	}
}
