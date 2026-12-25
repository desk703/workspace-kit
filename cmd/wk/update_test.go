package main

import (
	"strings"
	"testing"

	"github.com/desk703/workspace-kit/internal/update"
)

func TestUpdateCommand(t *testing.T) {
	t.Chdir(t.TempDir())
	help, _ := invokeWK(t, 0, "update", "--help")
	if !strings.Contains(help, "--check") || !strings.Contains(help, "--major") {
		t.Fatal(help)
	}
	for _, args := range [][]string{{"--check=false"}, {"--json"}, {"--check", "--major"}, {"--root", "."}, {"latest"}} {
		invokeWK(t, 2, append([]string{"update"}, args...)...)
	}
	// Only a dev build can exercise this query without a live release lookup.
	if testVersion() == "dev" {
		got := result[update.Result](t, "update", "--check")
		if got != (update.Result{Current: "dev"}) {
			t.Fatal(got)
		}
		invokeWK(t, 1, "update")
	}
}

func TestAgentUpgradeGuidance(t *testing.T) {
	for _, lang := range []string{"zh", "en"} {
		t.Run(lang, func(t *testing.T) {
			t.Chdir(t.TempDir())
			invokeWK(t, 0, "workspace", "init", "--lang", lang)
			guide := fixtureText(t, "AGENTS.md")
			if !strings.Contains(guide, "wk update --check --json") || !(strings.Contains(guide, "仅在用户明确要求时升级") || strings.Contains(guide, "only on explicit user request")) {
				t.Fatal(guide)
			}
			invokeWK(t, 0, "task", "new", "sample")
			invokeWK(t, 0, "check")
			if fixtureText(t, "AGENTS.md") != guide {
				t.Fatal("guide changed")
			}
		})
	}
}
