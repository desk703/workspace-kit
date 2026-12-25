//go:build ignore

// Run from the repository root. Go's test suite owns all scenarios and fixtures.
package main

import (
	"bytes"
	"crypto/sha256"
	"encoding/json"
	"flag"
	"fmt"
	"io/fs"
	"maps"
	"os"
	"os/exec"
	"path/filepath"
	"runtime"
	"slices"
	"strings"
)

const reportPath = "tests/.runs/latest.json"

type run struct {
	Version      string            `json:"version,omitempty"`
	SHA256       string            `json:"sha256,omitempty"`
	Cases        map[string]string `json:"cases"`
	Observations map[string]string `json:"observations,omitempty"`
	Failures     map[string]string `json:"failures,omitempty"`
}

type report struct {
	GoVersion string            `json:"goVersion"`
	Platform  string            `json:"platform"`
	Race      bool              `json:"race"`
	Suite     string            `json:"suite"`
	Passed    bool              `json:"passed"`
	Stage     string            `json:"stage"`
	Error     string            `json:"error,omitempty"`
	Candidate run               `json:"candidate"`
	Baseline  *run              `json:"baseline,omitempty"`
	Changes   map[string]string `json:"changes,omitempty"`
}

func goCmd(args ...string) error {
	cmd := exec.Command("go", args...)
	cmd.Stdout, cmd.Stderr = os.Stdout, os.Stderr
	return cmd.Run()
}

// Run the very same CLI tests in process or as a subprocess. Internal tests
// always describe the current source and must not be attributed to an old build.
func (r *run) test(binary, scope string, race bool) error {
	args := []string{"test", "-count=1", "-json", "-run=.", "-skip=^$"}
	if race {
		args = append(args, "-race")
	}
	cmd := exec.Command("go", append(args, scope)...)
	cmd.Stderr = os.Stderr
	if binary != "" {
		path, err := filepath.Abs(binary)
		if err != nil {
			return err
		}
		data, err := os.ReadFile(path)
		if err != nil {
			return err
		}
		r.SHA256 = fmt.Sprintf("%x", sha256.Sum256(data))
		version, err := exec.Command(path, "version").Output()
		if err != nil {
			return fmt.Errorf("wk version: %w", err)
		}
		binary, r.Version = path, strings.TrimSpace(string(version))
		fmt.Printf("wk %s  sha256=%s\n", r.Version, r.SHA256[:12])
	}
	cmd.Env = append(os.Environ(), "WK_TEST_BINARY="+binary, "WK_TEST_VERSION="+r.Version)
	raw, runErr := cmd.Output()
	r.Cases = map[string]string{}
	r.Observations = map[string]string{}
	r.Failures = map[string]string{}
	logs := map[string]string{}
	events := json.NewDecoder(bytes.NewReader(raw))
	for events.More() {
		var ev struct{ Action, Package, Test, Output string }
		if err := events.Decode(&ev); err != nil {
			return err
		}
		id := strings.TrimPrefix(ev.Package, "github.com/desk703/workspace-kit/") + "." + ev.Test
		if ev.Test == "" {
			if runErr != nil || strings.HasPrefix(ev.Output, "ok ") {
				fmt.Print(ev.Output)
			}
			continue
		}
		switch ev.Action {
		case "output":
			logs[id] += ev.Output
			if _, note, ok := strings.Cut(ev.Output, "OBSERVE: "); ok {
				r.Observations[id] = strings.TrimSpace(note)
				fmt.Println("观察", id, r.Observations[id])
			}
		case "pass", "skip", "fail":
			r.Cases[id] = ev.Action
			if ev.Action == "fail" {
				r.Failures[id] = logs[id]
				fmt.Print(logs[id])
			}
			if ev.Action == "skip" {
				fmt.Println("跳过", id)
			}
			delete(logs, id)
		}
	}
	if _, ok := r.Cases["cmd/wk.TestExampleWorkspaces"]; !ok {
		return fmt.Errorf("missing workspace checks for %s (%v)", scope, runErr)
	}
	if runErr != nil && len(r.Failures) == 0 {
		return fmt.Errorf("test infrastructure: %w", runErr)
	}
	return nil
}

// Include the actual test inputs, also for uncommitted test edits.
func suiteID() (string, error) {
	h := sha256.New()
	for _, root := range []string{"cmd", "internal", "examples", "scripts/check.go"} {
		err := filepath.WalkDir(root, func(path string, d fs.DirEntry, err error) error {
			if err != nil {
				return err
			}
			if d.IsDir() || (root != "examples" && path != "scripts/check.go" && !strings.HasSuffix(path, "_test.go")) {
				return nil
			}
			if !d.Type().IsRegular() {
				return fmt.Errorf("unexpected test input %s", path)
			}
			b, err := os.ReadFile(path)
			if err != nil {
				return err
			}
			fmt.Fprintf(h, "%s\x00%x\n", filepath.ToSlash(path), sha256.Sum256(b))
			return nil
		})
		if err != nil {
			return "", err
		}
	}
	return fmt.Sprintf("%x", h.Sum(nil)), nil
}

func (r *report) verify(full, race bool, binary, compare string) error {
	r.Stage = "inputs"
	id, err := suiteID()
	if err != nil {
		return err
	}
	r.Suite = id
	r.Stage = "vet"
	if err := goCmd("vet", "./..."); err != nil {
		return err
	}
	if binary == "" && full {
		r.Stage = "build"
		dir, err := os.MkdirTemp("", "wk-check-")
		if err != nil {
			return err
		}
		defer os.RemoveAll(dir)
		binary = filepath.Join(dir, "wk.exe")
		if err := goCmd("build", "-o", binary, "./cmd/wk"); err != nil {
			return err
		}
	}
	r.Stage = "tests"
	if err := r.Candidate.test(binary, "./...", race); err != nil {
		return err
	}
	if compare != "" {
		r.Stage = "comparison"
		r.Baseline = &run{}
		if err := r.Baseline.test(compare, "./cmd/wk", false); err != nil {
			return err
		}
		r.Changes = map[string]string{}
		ids := maps.Clone(r.Baseline.Cases)
		maps.Copy(ids, r.Candidate.Cases)
		for _, id := range slices.Sorted(maps.Keys(ids)) {
			if !strings.HasPrefix(id, "cmd/wk.") {
				continue
			}
			before, after := r.Baseline.Cases[id], r.Candidate.Cases[id]
			if before != after || r.Baseline.Observations[id] != r.Candidate.Observations[id] {
				change := fmt.Sprintf("%s %s -> %s %s", before, r.Baseline.Observations[id], after, r.Candidate.Observations[id])
				r.Changes[id] = change
				fmt.Println("差异", id, change)
			}
		}
	}
	r.Stage = "tests"
	if len(r.Candidate.Failures) > 0 {
		return fmt.Errorf("candidate tests failed")
	}
	got, err := suiteID()
	if err != nil {
		return err
	}
	if got != r.Suite {
		return fmt.Errorf("test inputs changed during run")
	}
	r.Stage = "complete"
	return nil
}

func main() {
	full := flag.Bool("regression", false, "exercise a freshly built wk")
	race := flag.Bool("race", false, "enable Go race detection")
	candidate := flag.String("candidate", "", "test an existing wk executable")
	compare := flag.String("compare", "", "also compare CLI tests against this executable")
	flag.Parse()
	if flag.NArg() != 0 || (*full && *candidate != "") {
		flag.Usage()
		os.Exit(2)
	}
	if err := os.MkdirAll(filepath.Dir(reportPath), 0755); err != nil {
		fmt.Fprintln(os.Stderr, err)
		os.Exit(1)
	}
	r := report{GoVersion: runtime.Version(), Platform: runtime.GOOS + "/" + runtime.GOARCH, Race: *race}
	err := r.verify(*full || *compare != "", *race, *candidate, *compare)
	r.Passed = err == nil
	if err != nil {
		r.Error = err.Error()
		fmt.Fprintln(os.Stderr, r.Stage, err)
	}
	data, err := json.MarshalIndent(r, "", "  ")
	if err == nil {
		err = os.WriteFile(reportPath, append(data, '\n'), 0644)
	}
	if err != nil {
		fmt.Fprintln(os.Stderr, err)
		os.Exit(1)
	}
	fmt.Println("验证报告", reportPath)
	if !r.Passed {
		os.Exit(1)
	}
}
