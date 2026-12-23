package main

import (
	"flag"
	"fmt"
	"io"
	"strings"

	"github.com/desk703/workspace-kit/internal/i18n"
)

func usage(lang i18n.Language) string {
	return `Workspace Kit · wk COMMAND [--root DIR] [--json] [--lang auto|en|zh]
  prime | inspect | init | version
  workflow [task|skill|review]
  task list [--parent ID] [--kind KIND] [--status STATE] [--query TEXT]
  task new ID [--kind KIND] | task show [ID] | task prime [ID] [--handoff]
  task update [ID] [--status STATE] [--next TEXT] [--kind KIND] [--owner NAME] [--if-match REV] [--dry-run] [--add-fields]
  skill list | skill new NAME | skill show NAME | skill check
  repo list | repo path NAME | repo status [NAME]
  check run ID    ` + lang.Text(`Execute one trusted check (no --json)

Without --root, find the nearest workspace-kit.json up to the Git boundary.
Use ID or PARENT/CHILD for tasks. Omit a task ID only inside its directory. Use wk workflow for guidance.
--lang overrides WK_LANG. auto follows the system and uses English unless the locale is Chinese.
`,
		`执行一项已信任的检查（不支持 --json）

省略 --root 时，向上查找最近的 workspace-kit.json，遇到 Git 边界停止。
任务用 ID 或 PARENT/CHILD 指定。只在任务目录内可省略 ID。运行 wk workflow 查看指南。
--lang 优先于 WK_LANG。auto 跟随系统，中文环境显示简体中文，其他环境显示英文。
`)
}

func printHelp(out io.Writer, flags *flag.FlagSet, lang i18n.Language) {
	fmt.Fprint(out, usage(lang))
	fmt.Fprintln(out, lang.Text("\nOptions", "\n可用选项"))
	descriptions := map[string]string{
		"help":       "显示帮助",
		"root":       "指定工作区目录",
		"lang":       "界面语言（auto、en、zh）",
		"json":       "输出单个 JSON 对象",
		"kind":       "任务类型",
		"parent":     "列出指定任务的直属子任务",
		"status":     "任务状态（planned、active、blocked、review、done）",
		"query":      "匹配 ID 或标题",
		"handoff":    "附上交接清单",
		"owner":      "任务负责人",
		"next":       "下一步（空值可清除）",
		"if-match":   "预期的任务卡版本",
		"dry-run":    "预览修改后的完整任务卡",
		"add-fields": "允许添加缺失的卡头字段",
	}
	flags.VisitAll(func(f *flag.Flag) {
		if f.Name != "h" {
			description := f.Usage
			if zh, ok := descriptions[f.Name]; ok {
				description = lang.Text(description, zh)
			}
			fmt.Fprintf(out, "  --%-12s %s\n", f.Name, description)
		}
	})
}

// The flag package returns untyped errors. Keep details from unknown formats.
func flagError(lang i18n.Language, err error) string {
	msg := err.Error()
	if strings.HasSuffix(msg, "for flag -lang: expected auto, en or zh") || msg == "flag needs an argument: -lang" {
		return lang.Text("use --lang auto, en or zh", "请使用 --lang auto、en 或 zh")
	}
	if lang != i18n.Chinese {
		return msg
	}
	if name, ok := strings.CutPrefix(msg, "flag provided but not defined: -"); ok {
		return "未知选项 --" + name
	}
	if name, ok := strings.CutPrefix(msg, "flag needs an argument: -"); ok {
		return "请为 --" + name + " 指定参数"
	}
	return "参数错误：" + msg
}
