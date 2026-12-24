package main

import (
	"os"
	"strings"

	"github.com/desk703/workspace-kit/internal/i18n"
)

// The first nonempty POSIX setting wins, including C and POSIX.
func systemLanguage(getenv func(string) string, native func() string) i18n.Language {
	for _, key := range []string{"LC_ALL", "LC_MESSAGES", "LANG"} {
		if value := strings.TrimSpace(getenv(key)); value != "" {
			return locale(value)
		}
	}
	return locale(native())
}

func locale(tag string) i18n.Language {
	tag = strings.ToLower(strings.TrimSpace(tag))
	if i := strings.IndexAny(tag, "-_.@"); i >= 0 {
		tag = tag[:i]
	}
	if tag == "zh" {
		return i18n.Chinese
	}
	return i18n.English
}

func languageName(value string) (string, bool) {
	switch strings.ToLower(strings.ReplaceAll(strings.TrimSpace(value), "_", "-")) {
	case "auto":
		return "auto", true
	case "en", "en-us", "en-gb":
		return "en", true
	case "zh", "zh-cn", "zh-hans":
		return "zh", true
	default:
		return "en", false
	}
}

func language(value string) i18n.Language {
	name, _ := languageName(value)
	switch name {
	case "auto":
		return systemLanguage(os.Getenv, nativeLanguage)
	case "zh":
		return i18n.Chinese
	default:
		return i18n.English
	}
}

var chineseLabels = map[string]string{
	"planned": "计划中", "active": "进行中", "blocked": "受阻", "review": "待评审", "done": "已完成", "unknown": "未知",
	"none": "无", "resolved": "已定位", "unresolved": "无法定位", "defaults": "默认配置",
	"unverified": "未核验", "verified": "已核验", "mismatch": "身份不符",
	"unavailable": "不可用", "clean": "无改动", "modified": "有改动",
}

// Only use this for built-in state values, never user-supplied text.
func (o options) label(value string) string {
	if o.lang == i18n.Chinese {
		if text, ok := chineseLabels[value]; ok {
			return text
		}
	}
	return value
}
