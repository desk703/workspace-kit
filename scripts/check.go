//go:build ignore

// Run from the repository root with go run ./scripts/check.go.
package main

import (
	"fmt"
	"os"
	"os/exec"
)

func main() {
	for _, args := range [][]string{
		{"vet", "./..."},
		{"test", "-count=1", "./..."},
		{"run", "./cmd/wk", "prime", "--root", "examples/team", "--json"},
		{"run", "./cmd/wk", "inspect", "--root", "examples/team"},
		{"run", "./cmd/wk", "prime", "--root", "examples/team-en", "--json"},
		{"run", "./cmd/wk", "inspect", "--root", "examples/team-en"},
	} {
		cmd := exec.Command("go", args...)
		cmd.Stdout, cmd.Stderr = os.Stdout, os.Stderr
		if err := cmd.Run(); err != nil {
			fmt.Fprintln(os.Stderr, cmd, err)
			os.Exit(1)
		}
	}
}
