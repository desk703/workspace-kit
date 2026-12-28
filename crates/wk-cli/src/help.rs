//! Help is available even outside a workspace or with invalid local settings.
use super::{Command, Language};
use std::fmt::Write;

const USAGE: &str = "wk [--lang en|zh|auto] [--root DIR] [--json]
wk help
wk version
wk update [--check [--json] | --major]
wk find [QUERY] [--kind domain|skill|tool]
wk workspace init [--name NAME] [--id ID]
wk workspace list
wk workspace link NAME PATH
wk workspace unlink NAME
wk task new ID [--kind KIND] [--owner NAME] [--parent ID] [--domain ID] [--related IDS] [--repos NAMES] [--task-copies NAMES]
wk task list [--archived] [--parent ID] [--kind KIND] [--query TEXT] [--domain DOMAIN] [--status planned|active|blocked|review|done]
wk task show [ID] [--handoff] [--archived]
wk task update [ID] [--owner NAME] [--parent ID] [--domain ID] [--related IDS] [--repos NAMES] [--task-copies NAMES] [--next TEXT] [--status STATE] [--if-match REV] [--dry-run]
wk task archive ID
wk task restore ID
wk repo add NAME OWNER/REPO
wk repo remove NAME
wk repo list [--task ID]
wk repo path NAME [--task ID]
wk repo status [NAME] [--task ID]
wk check [--json] [--git]
wk check list
wk check run NAME";

pub(super) fn render(command: Command, lang: Language) -> String {
    use Command::*;
    let mut text = match command {
        Spec(spec) => {
            let command = format!("wk {}", spec.id);
            let explanation = lang.text(
                "Run wk with this type alone for its offline specification. Add --help to an operation for its options.",
                "用 wk 加类型名离线查阅规范。操作命令后加 --help 查看参数。",
            );
            let mut text = format!("{command} [--lang en|zh|auto] [--json]\n{explanation}\n");
            for line in USAGE.lines().filter(|line| line.starts_with(&command)) {
                writeln!(text, "{line}").expect("writing to a string");
            }
            text
        }
        Upgrade => format!("wk update [--check [--json] | --major]\n{}\n", lang.text(
            "Use --check to query GitHub without installing. Run wk update only on explicit request. Review changes before allowing a major upgrade with --major.",
            "用 --check 查询 GitHub，不安装。仅在用户明确要求时运行 wk update。跨主版本前先查看变更，再用 --major 明确允许。")),
        Check => format!("wk check [--json] [--git] [--root DIR] [--lang en|zh|auto]\n{}\n", lang.text(
            "Read-only offline validation of the workspace. Warnings exit 0. Errors exit 1 with the report. Use wk check list or wk check run NAME for external checks.",
            "只读离线检查工作区。仅有警告时退出 0，发现错误时输出报告并退出 1。用 wk check list 查看外部检查，wk check run NAME 显式执行。")),
        Init => format!("wk workspace init [--name NAME] [--id ID] [--root DIR] [--lang en|zh|auto] [--json]\n{}\n", lang.text(
            "Initialize an existing directory. Keep existing guides and Git rules. By default use the directory name and generate a stable ID. Use --name=--help for literal option text. Conflicting --root or --id values are rejected.",
            "初始化已有目录。保留已有指引和 Git 规则。默认取目录名并生成稳定 ID。若名称是选项文本，请用 --name=--help。不接受冲突的 --root 或 --id。")),
        _ => format!("{}\n{}\n{USAGE}\n{}\n", lang.text(
            "Run wk for the current context. Use a type command such as wk task for its offline specification. The default is English. --lang auto follows the system.",
            "运行 wk 查看当前上下文。用类型命令（如 wk task）离线查阅规范。默认使用英语，--lang auto 跟随系统。"),
            super::spec::commands().collect::<Vec<_>>().join("  ·  "),
            lang.text(
            "Pass literal options as --owner=--dry-run or --next=--help. Writes reject conflicting --root or --if-match values. Do not disable --dry-run or --help after enabling it.",
            "若要写入选项文本，请用 --owner=--dry-run 或 --next=--help。写入时拒绝冲突的 --root 或 --if-match，已开启的 --dry-run 或 --help 不能在同一命令中关闭。")),
    };
    text.push_str(lang.text("\nOptions\n", "\n可用选项\n"));
    let mut option = |name: &str, en, zh| {
        writeln!(text, "  {name:<14} {}", lang.text(en, zh)).expect("writing to a string");
    };
    option("--help", "Show help", "显示帮助");
    option(
        "--lang",
        "Interface language (auto, en or zh)",
        "界面语言（auto、en、zh）",
    );
    if !matches!(command, Upgrade | Spec(_)) {
        option(
            "--root",
            "Use the specified workspace directory",
            "指定工作区目录",
        );
    }
    match command {
        CheckRun => {}
        Upgrade => option(
            "--json",
            "Return JSON with --check only",
            "仅查询更新时输出 JSON",
        ),
        _ => option("--json", "Return one JSON object", "输出单个 JSON 对象"),
    }
    match command {
        Upgrade => {
            option(
                "--check",
                "Check for a stable release without installing it",
                "仅查询 GitHub 稳定版，不安装",
            );
            option(
                "--major",
                "Allow a major version upgrade",
                "允许跨主版本升级",
            );
        }
        Check => option(
            "--git",
            "Verify checkouts and local data isolation with Git",
            "使用本机 Git 核对工作副本及本机数据隔离",
        ),
        Init => {
            option(
                "--id",
                "Stable workspace ID (generated by default)",
                "稳定的工作区 ID，默认自动生成",
            );
            option(
                "--name",
                "Workspace name (defaults to the directory name)",
                "工作区名称，默认取目录名",
            );
        }
        Find => option(
            "--kind",
            "Capability type (domain, skill or tool)",
            "能力类型（domain、skill 或 tool）",
        ),
        RepoList | RepoPath | RepoStatus => option(
            "--task",
            "Resolve checkouts for the specified task ID",
            "按任务 ID 定位仓库",
        ),
        Show => {
            option(
                "--archived",
                "Read an archived task by ID",
                "按 ID 读取归档任务",
            );
            option("--handoff", "Return a handoff summary", "附上交接清单");
        }
        List => {
            option("--archived", "List archived tasks", "列出归档任务");
            option(
                "--parent",
                "List direct children of this task ID",
                "列出指定父任务的直接子任务",
            );
            option("--kind", "Filter by task type", "按任务类型筛选");
            option(
                "--domain",
                "Match a primary or related domain",
                "匹配主领域或关联领域",
            );
            option("--query", "Match ID or title", "匹配 ID 或标题");
            option("--status", "Filter by task status", "按任务状态筛选");
        }
        New | Update => {
            option("--owner", "Task owner", "任务负责人");
            option("--parent", "Parent task ID", "父任务 ID");
            option("--domain", "Primary domain ID", "主领域 ID");
            option(
                "--related",
                "Related domain IDs, comma-separated",
                "关联领域，逗号分隔",
            );
            option(
                "--repos",
                "Repository names, comma-separated",
                "仓库名称，逗号分隔",
            );
            option(
                "--task-copies",
                "Repositories requiring separate checkouts, comma-separated",
                "必须使用独立副本的仓库名称，逗号分隔",
            );
            if command == New {
                option(
                    "--kind",
                    "Classification ID (default general)",
                    "任务分类 ID，默认为 general",
                );
            } else {
                option(
                    "--next",
                    "Next action (an empty value clears it)",
                    "下一步（空值可清除）",
                );
                option(
                    "--status",
                    "Task status (planned, active, blocked, review or done)",
                    "任务状态（planned、active、blocked、review、done）",
                );
                option(
                    "--if-match",
                    "Require the original task card revision",
                    "预期的任务卡版本",
                );
                option(
                    "--dry-run",
                    "Preview the complete edited card without writing",
                    "预览修改后的完整任务卡，不写入文件",
                );
            }
        }
        _ => {}
    }
    text
}
