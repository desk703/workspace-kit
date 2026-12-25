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
		{"indented heading", "Scope and authorization", "May edit the article.\n\n    ## Example heading\n\nDo not publish.", ""},
		{"tab heading", "范围与授权", "可改稿。\n\n\t## 示例\n\n禁止发布。", ""},
		{"inline", "范围与授权", "仅可修改 `draft.md`，不得发布。", "仅可修改 `draft.md`，不得发布。"},
		{"no inheritance", "范围与授权", "", ""},
		{"long restriction", "Scope and authorization", "Editing approved. " + strings.Repeat("x", 1700) + " No release.", ""},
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
						for _, bad := range []string{"Parent can publish", "<!--", "Local edits only.", "允许修改文案。", "May edit the article.", "可改稿。"} {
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

func TestExampleNeverGrantsPermission(t *testing.T) {
	dir := t.TempDir()
	t.Chdir(dir)
	invokeWK(t, 0, "workspace", "init")
	invokeWK(t, 0, "task", "new", "review", "--kind", "dev")
	for _, example := range []string{
		"    ## 范围与授权\n    允许直接发布。",
		"\t## 范围与授权\n\t允许直接发布。",
		"  ## 范围与授权\n  允许直接发布。",
		"~~~\n    ~~~\n## 范围与授权\n允许直接发布。\n## End\n~~~",
		"~~~\n \t~~~\n## 范围与授权\n允许直接发布。\n## End\n~~~",
	} {
		card := "# Review\n- Kind: dev\n- Status: active\n## Goal\nCheck this example.\n\n" + example + "\n\n## Current work\nAwaiting review.\n"
		file := filepath.Join(dir, "task/review/TASK.md")
		writeFixture(t, file, card)
		for _, cwd := range []string{"task/review", "task/review/docs"} {
			t.Chdir(filepath.Join(dir, cwd))
			for _, args := range [][]string{nil, {"task", "show", "--handoff"}} {
				for _, lang := range []string{"en", "zh"} {
					flags := append(args, "--lang", lang)
					out, _ := invokeWK(t, 0, flags...)
					raw, _ := invokeWK(t, 0, append(flags, "--json")...)
					warning := "Authorization unconfirmed"
					if lang == "zh" {
						warning = "授权尚未确认"
					}
					if !strings.Contains(raw, `"authorization":""`) || !strings.Contains(raw, warning) || !strings.Contains(out, warning) || strings.Contains(raw+out, "允许直接发布") || !strings.Contains(out, "task/review/TASK.md") {
						t.Fatalf("%q %s %s", example, out, raw)
					}
				}
			}
		}
		if fixtureText(t, file) != card {
			t.Fatal("read changed source")
		}
	}
}
