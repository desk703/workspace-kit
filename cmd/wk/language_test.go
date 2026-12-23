package main

import (
	"bytes"
	"encoding/json"
	"os"
	"path/filepath"
	"strings"
	"testing"

	"github.com/desk703/workspace-kit/internal/i18n"
)

func TestSystemLanguage(t *testing.T) {
	for _, tc := range []struct {
		all, messages, lang, native string
		want                        i18n.Language
	}{
		{"C.UTF-8", "zh", "zh_CN.UTF-8", "", i18n.English},
		{"", "POSIX", "zh_CN", "", i18n.English},
		{"", "zh_CN.UTF-8", "en_US.UTF-8", "", i18n.Chinese},
		{"zh-Hant-TW", "en", "en", "", i18n.Chinese},
		{"", "", "ZH@variant", "", i18n.Chinese},
		{"", "", "fr_FR", "zh", i18n.English},
		{"", "", "", "zh-Hans-CN", i18n.Chinese},
		{"", "", "", "", i18n.English},
	} {
		env := map[string]string{"LC_ALL": tc.all, "LC_MESSAGES": tc.messages, "LANG": tc.lang}
		got := systemLanguage(func(key string) string { return env[key] }, func() string {
			if tc.all+tc.messages+tc.lang != "" {
				t.Fatal("unexpected native lookup")
			}
			return tc.native
		})
		if got != tc.want {
			t.Errorf("%+v: got %v", tc, got)
		}
	}
}

func invokeWK(t *testing.T, want int, args ...string) (string, string) {
	t.Helper()
	var out, stderr bytes.Buffer
	if rc := run(args, &out, &stderr); rc != want || (rc == 0) != (stderr.Len() == 0) {
		t.Fatalf("%v: exit %d, stdout %q, stderr %q", args, rc, out.String(), stderr.String())
	}
	if strings.Contains(out.String()+stderr.String(), "%!") {
		t.Fatalf("bad format: %s %s", out.String(), stderr.String())
	}
	return out.String(), stderr.String()
}

func TestLanguageSelection(t *testing.T) {
	t.Setenv("LC_ALL", "zh_CN.UTF-8")
	for _, tc := range []struct {
		env  string
		args []string
		want string
	}{
		{"", nil, "跟随系统"},
		{"en", []string{"--help"}, "follows the system"},
		{"en", []string{"--help", "--lang", "auto"}, "跟随系统"},
		{"zh", []string{"--lang=en", "help"}, "follows the system"},
		{"en", []string{"help", "--lang=zh-CN"}, "跟随系统"},
		{"unsupported", nil, "follows the system"},
		{"zh", []string{"task", "update", "--help", "--lang", "en"}, "expected card revision"},
		{"en", []string{"--lang", "zh", "task", "update", "-h"}, "预期的任务卡版本"},
		{"en", []string{"task", "new", "--lang=zh", "-h"}, "任务类型"},
	} {
		t.Setenv("WK_LANG", tc.env)
		got, _ := invokeWK(t, 0, tc.args...)
		if !strings.Contains(got, tc.want) {
			t.Errorf("%v: %q", tc.args, got)
		}
	}
}

func TestLocalizedDiagnosticsBeforeWrite(t *testing.T) {
	dir := t.TempDir()
	t.Chdir(dir)
	t.Setenv("WK_LANG", "zh")
	for _, tc := range []struct {
		args []string
		code int
		want string
	}{
		{[]string{"--lang", "fr", "init"}, 2, "--lang auto"},
		{[]string{"init", "--lang="}, 2, "--lang auto"},
		{[]string{"init", "--lang"}, 2, "--lang auto"},
		{[]string{"init", "--bogus"}, 2, "未知选项"},
		{[]string{"task", "new", "--lang", "zh"}, 2, "需要指定 ID"},
		{[]string{"task", "list", "--parent="}, 2, "--parent 不能为空"},
		{[]string{"task", "update", "example", "--if-match="}, 2, "--if-match 不能为空"},
		{[]string{"check", "run", "tools", "--json"}, 2, "不支持 --json"},
		{[]string{"workflow", "bad"}, 1, "未知的工作流主题"},
		{[]string{"workflow", "bad", "--lang", "en"}, 1, "unknown workflow topic"},
		{[]string{"task", "list", "--status", "bad"}, 1, "无法识别状态"},
		{[]string{"task", "show", "absent", "--json"}, 1, "不存在"},
	} {
		got, msg := invokeWK(t, tc.code, tc.args...)
		if got != "" || !strings.Contains(msg, tc.want) {
			t.Errorf("%v: %q %q", tc.args, got, msg)
		}
	}
	if files, err := os.ReadDir(dir); err != nil || len(files) != 0 {
		t.Fatal(files, err)
	}
}

func TestHumanOutputAndStableJSON(t *testing.T) {
	dir := t.TempDir()
	t.Chdir(dir)
	invokeWK(t, 0, "init", "--lang", "zh")
	invokeWK(t, 0, "task", "new", "sample", "--lang", "zh")
	invokeWK(t, 0, "task", "update", "sample", "--next", "--lang=zh", "--status", "review", "--owner", "英文 owner", "--add-fields")
	invokeWK(t, 0, "skill", "new", "trial", "--lang", "zh")
	card, err := os.ReadFile(filepath.Join(dir, "task", "sample", "TASK.md"))
	if err != nil || !bytes.Contains(card, []byte("- Next: --lang=zh")) {
		t.Fatalf("%s %v", card, err)
	}
	for _, tc := range []struct {
		args   []string
		en, zh string
	}{
		{[]string{"prime"}, "Follow this project's rules", "按本仓规则工作"},
		{[]string{"task", "list"}, "[review]", "[待评审]"},
		{[]string{"task", "show", "sample"}, string(card), string(card)},
		{[]string{"task", "prime", "sample", "--handoff"}, "Handoff checklist", "交接核对"},
		{[]string{"workflow", "task"}, "Find a task", "找到任务"},
		{[]string{"workflow", "review"}, "List the baseline", "写明基线"},
		{[]string{"workflow", "skill"}, "Check the project's", "先查本仓"},
		{[]string{"skill", "list"}, "provide a description", "请填写技能描述"},
		{[]string{"skill", "show", "trial"}, "## Steps", "## Steps"},
		{[]string{"inspect"}, "Skill  ", "技能  "},
	} {
		var previous string
		for _, lang := range []string{"en", "zh"} {
			args := append([]string{"--lang", lang}, tc.args...)
			out, _ := invokeWK(t, 0, args...)
			want := tc.en
			if lang == "zh" {
				want = tc.zh
			}
			if !strings.Contains(out, want) {
				t.Errorf("%v: %s", args, out)
			}
			data, _ := invokeWK(t, 0, append(args, "--json")...)
			if !json.Valid([]byte(data)) || (previous != "" && previous != data) {
				t.Fatalf("%v: JSON changed with UI language\n%s\n%s", args, previous, data)
			}
			previous = data
		}
	}
	after, err := os.ReadFile(filepath.Join(dir, "task", "sample", "TASK.md"))
	if err != nil || !bytes.Equal(after, card) {
		t.Fatal("read changed the card", err)
	}
}
