package main

import (
	"flag"
	"fmt"
	"io"
	"strings"

	"github.com/desk703/workspace-kit/internal/i18n"
)

func usage(lang i18n.Language) string {
	return lang.Text("Run wk to locate your work. English is the default. --lang auto follows the system.\n", "运行 wk 定位工作。默认使用英文，--lang auto 跟随系统。\n") +
		`wk [--root DIR] [--json] [--lang auto|en|zh]
  find [QUERY] [--kind domain|skill|tool]
  workspace init [--name NAME] [--id ID] | list | link NAME PATH | unlink NAME
  task templates [KIND]
  task new ID [--kind KIND] [--parent ID] [--domain ID] [--related IDS] [--repos NAMES] [--task-copies NAMES]
  task list [--parent ID] [--kind KIND] [--status STATE] [--query TEXT] [--domain ID] [--archived]
  task show [ID] [--archived] [--handoff]
  task update [ID] [--status STATE] [--next TEXT] [--owner NAME] [--parent ID]
                   [--domain ID] [--related IDS] [--repos NAMES] [--task-copies NAMES] [--if-match REV] [--dry-run]
  task archive ID | restore ID
  repo add NAME OWNER/REPO | remove NAME
  repo list | path NAME | status [NAME]  [--task ID]
  check [--git] | check list | check run NAME
  version
  update [--check [--json] | --major]
`
}

func printHelp(out io.Writer, flags *flag.FlagSet, lang i18n.Language, command string) {
	fmt.Fprint(out, usage(lang))
	fmt.Fprintln(out, lang.Text("\nOptions", "\n可用选项"))
	descriptions := map[string]string{
		"task-copies": "必须使用独立副本的仓库名称，逗号分隔", "id": "稳定的工作区 ID",
		"check": "仅查询 GitHub 稳定版，不安装", "major": "允许跨主版本升级",
		"git":      "使用本机 Git 核对工作副本及本机数据隔离",
		"help":     "显示帮助",
		"root":     "指定工作区目录",
		"lang":     "界面语言（auto、en、zh）",
		"json":     "输出单个 JSON 对象",
		"kind":     "任务类型",
		"parent":   "父任务 ID",
		"status":   "任务状态（planned、active、blocked、review、done）",
		"query":    "匹配 ID 或标题",
		"handoff":  "附上交接清单",
		"owner":    "任务负责人",
		"next":     "下一步（空值可清除）",
		"if-match": "预期的任务卡版本",
		"dry-run":  "预览修改后的完整任务卡",
		"domain":   "主领域 ID", "related": "关联领域，逗号分隔", "repos": "仓库名称，逗号分隔", "archived": "列出已归档任务", "name": "工作区名称", "task": "按任务定位仓库",
	}
	if command == "find" {
		descriptions["kind"] = "能力类型（domain、skill 或 tool）"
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
