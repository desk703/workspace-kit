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

func TestLanguageSelection(t *testing.T) {
	t.Setenv("LC_ALL", "zh_CN.UTF-8")
	for _, tc := range []struct {
		env  string
		args []string
		want string
	}{
		{"", []string{"--help"}, "Run wk"},
		{"auto", []string{"--help"}, "跟随系统"},
		{"en", []string{"--help"}, "follows the system"},
		{"en", []string{"--help", "--lang", "auto"}, "跟随系统"},
		{"zh", []string{"--lang=en", "help"}, "follows the system"},
		{"en", []string{"help", "--lang=zh-CN"}, "跟随系统"},
		{"unsupported", []string{"--help"}, "follows the system"},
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

func TestNewFilesDefaultToEnglish(t *testing.T) {
	t.Chdir(t.TempDir())
	t.Setenv("LC_ALL", "zh_CN.UTF-8")
	t.Setenv("WK_LANG", "")
	invokeWK(t, 0, "workspace", "init", "--name", "Studio")
	invokeWK(t, 0, "task", "new", "export", "--kind", "dev")
	for file, marker := range map[string]string{
		"AGENTS.md":             "# Workspace",
		"task/export/AGENTS.md": "# Task",
		"task/export/TASK.md":   "## Goal",
	} {
		if !strings.Contains(fixtureText(t, file), marker) {
			t.Errorf("%s missing %q", file, marker)
		}
	}
	t.Setenv("WK_LANG", "auto")
	invokeWK(t, 0, "task", "new", "review")
	if !strings.Contains(fixtureText(t, "task/review/TASK.md"), "## 目标") {
		t.Error("auto did not follow the Chinese locale")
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
		{[]string{"workspace", "init", "--lang="}, 2, "--lang auto"},
		{[]string{"workspace", "init", "--lang"}, 2, "--lang auto"},
		{[]string{"workspace", "init", "--bogus"}, 2, "未知选项"},
		{[]string{"task", "new", "--lang", "zh"}, 2, "需要指定 ID"},
		{[]string{"task", "list", "--parent="}, 2, "--parent 不能为空"},
		{[]string{"task", "update", "example", "--if-match="}, 2, "--if-match 不能为空"},
		{[]string{"check", "run", "tools", "--json"}, 2, "不支持 --json"},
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
	invokeWK(t, 0, "workspace", "init", "--lang", "zh")
	invokeWK(t, 0, "task", "new", "sample", "--lang", "zh")
	invokeWK(t, 0, "task", "update", "sample", "--next", "--lang=zh", "--status", "review", "--owner", "英文 owner")
	card, err := os.ReadFile(filepath.Join(dir, "task", "sample", "TASK.md"))
	if err != nil || !bytes.Contains(card, []byte("- 下一步：--lang=zh")) {
		t.Fatalf("%s %v", card, err)
	}
	for _, tc := range []struct {
		args   []string
		en, zh string
	}{
		{[]string{"task", "list"}, "[review]", "[待评审]"},
		{[]string{"task", "show", "sample"}, string(card), string(card)},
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
