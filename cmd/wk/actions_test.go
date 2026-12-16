package main

import (
	"bytes"
	"encoding/json"
	"path/filepath"
	"strings"
	"testing"
)

func TestWorkflowCLI(t *testing.T) {
	dir := t.TempDir()
	t.Chdir(dir)
	invoke := func(success bool, args ...string) map[string]any {
		t.Helper()
		var stdout, stderr bytes.Buffer
		rc := run(append(args, "--json"), &stdout, &stderr)
		if (rc == 0) != success {
			t.Fatalf("%v: %d %s %s", args, rc, stdout.String(), stderr.String())
		}
		var data map[string]any
		if success && (json.Unmarshal(stdout.Bytes(), &data) != nil || data["schemaVersion"] != float64(1)) {
			t.Fatal(stdout.String())
		}
		return data
	}
	invoke(true, "init")
	invoke(true, "task", "new", "sample")
	invoke(true, "task", "new", "another")
	invoke(false, "task", "update", "--status", "done")
	invoke(false, "task", "list", "--status", "invalid")
	for _, topic := range []string{"review", "skill", "task"} {
		data := invoke(true, "workflow", topic)
		if data["version"] != version || data["instructions"] == "" {
			t.Fatal(data)
		}
	}
	invoke(false, "workflow", "unknown")
	invoke(true, "repo", "list")
	invoke(true, "repo", "status")
	invoke(true, "skill", "new", "test-guide")
	invoke(true, "skill", "list")
	invoke(true, "skill", "show", "test-guide")
	invoke(false, "skill", "check")
	t.Chdir(filepath.Join(dir, "task", "sample", "local"))
	task := invoke(true, "task", "prime", "--handoff")
	rev := task["revision"].(string)
	invoke(true, "task", "update", "--status", "review", "--next", "对照样本", "--if-match", rev)
	invoke(false, "task", "update", "--next", "旧进度", "--if-match", rev)
	cards := invoke(true, "task", "list", "--query", "SAMP", "--status", "review")
	if len(cards["tasks"].([]any)) != 1 || cards["counts"].(map[string]any)["planned"] != float64(1) {
		t.Fatal(cards)
	}
	body := invoke(true, "task", "show")["body"].(string)
	if !strings.Contains(body, "- Next: 对照样本") {
		t.Fatal(body)
	}
	invoke(true, "task", "update", "--next", "")
	if strings.Contains(invoke(true, "task", "show")["body"].(string), "对照样本") {
		t.Fatal("did not clear next")
	}
	if invoke(true, "prime", "--root", ".")["workspace"] != "local" {
		t.Fatal("explicit root ignored")
	}
}
