package main

import (
	"encoding/json"
	"path/filepath"
	"strings"
	"testing"
)

func TestAuthorizationSurfaces(t *testing.T) {
	dir := t.TempDir()
	t.Chdir(dir)
	invokeWK(t, 0, "workspace", "init")
	invokeWK(t, 0, "task", "new", "parent")
	invokeWK(t, 0, "task", "new", "child", "--kind", "dev", "--parent", "parent")
	writeFixture(t, "task/parent/TASK.md", "# Parent\n- Kind: dev\n- Status: active\n## Scope and authorization\nParent can publish\n")
	for _, tc := range []struct{ name, heading, body, want string }{
		{"Chinese", "范围与授权", "允许修改文案。\n<!-- begin -->只能改本地草稿，禁止发布。<!-- end -->", ""},
		{"English", "Scope and authorization", "Local edits only.\n<!-- begin -->Do not publish.<!-- end -->", ""},
		{"read only", "范围与授权", "仅调研，禁止修改。", "仅调研，禁止修改。"},
		{"template hint", "Scope and authorization", "<!-- hint -->\nResearch only.", "Research only."},
		{"no inheritance", "范围与授权", "", ""},
		{"conflict", "范围与授权", "Local edits only.\n## Scope and authorization\nDo not edit.", ""},
	} {
		t.Run(tc.name, func(t *testing.T) {
			file := filepath.Join(dir, "task/child/TASK.md")
			card := "# Draft\n- Kind: dev\n- Status: active\n- Parent: parent\n- Next: Implement and publish\n## 目标\nCheck facts\n## " + tc.heading + "\n" + tc.body + "\n## Current work\nDraft ready\n"
			writeFixture(t, file, card)
			for _, cwd := range []string{"task/child", "task/child/docs"} {
				t.Chdir(filepath.Join(dir, cwd))
				for _, lang := range []string{"zh", "en"} {
					label, unknown := "Scope and authorization ", "Unconfirmed"
					if lang == "zh" {
						label, unknown = "范围与授权 ", "尚未确认"
					}
					for _, args := range [][]string{{"--lang", lang}, {"task", "show", "--handoff", "--lang", lang}} {
						out, _ := invokeWK(t, 0, args...)
						raw, _ := invokeWK(t, 0, append(args, "--json")...)
						var envelope struct {
							Result struct {
								Authorization           *string
								Goal, Current, Revision string
								Warnings                []string
								Task                    struct{ Next, ParentID string }
							}
						}
						if err := json.Unmarshal([]byte(raw), &envelope); err != nil {
							t.Fatal(err)
						}
						r := envelope.Result
						want := tc.want
						if want == "" {
							want = unknown
						}
						if r.Authorization == nil || *r.Authorization != tc.want || !strings.Contains(out, label+want+"\n") || r.Goal != "Check facts" || r.Current != "Draft ready" || r.Task.Next != "Implement and publish" || r.Task.ParentID != "parent" || r.Revision == "" {
							t.Fatalf("%s %v\n%s\n%s", cwd, args, out, raw)
						}
						if tc.want == "" && !strings.Contains(strings.ToLower(strings.Join(r.Warnings, " ")), strings.ToLower(unknown)) {
							t.Fatal(raw)
						}
						for _, bad := range []string{"Parent can publish", "<!--", "Local edits only.", "允许修改文案。"} {
							if strings.Contains(raw+out, bad) {
								t.Fatal(bad, raw, out)
							}
						}
					}
				}
			}
			if fixtureText(t, file) != card {
				t.Fatal("card changed")
			}
		})
	}
}
