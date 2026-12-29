//! Help is available even outside a workspace or with invalid local settings.
use super::{Command, Language};
use Command::*;
use std::fmt::Write;

// One syntax line per operation, shared by every help level.
const USAGE: &[(Command, &str)] = &[
    (View, "wk [--lang en|zh|auto] [--root DIR] [--json]"),
    (Help, "wk help"),
    (Version, "wk version"),
    (Upgrade, "wk update [--check [--json] | --major]"),
    (Find, "wk find [QUERY] [--kind domain|skill|tool]"),
    (Init, "wk workspace init [--name NAME] [--id ID]"),
    (Links, "wk workspace list [--tree [--max-depth N]]"),
    (
        TodoNew,
        "wk todo new --title TEXT [--target ID] [--background TEXT] [--expect TEXT] [--repos NAMES]",
    ),
    (
        TodoList,
        "wk todo list [--archived] [--status open|in_progress|done|dismissed]",
    ),
    (TodoShow, "wk todo show ID"),
    (TodoPublish, "wk todo publish ID [--dry-run]"),
    (TodoSync, "wk todo sync"),
    (TodoPromote, "wk todo promote ID --task TASK_ID"),
    (
        TodoUpdate,
        "wk todo update ID [--status open|in_progress|done|dismissed] [--progress TEXT] [--result TEXT]",
    ),
    (TodoRemove, "wk todo remove ID"),
    (Link, "wk workspace link NAME PATH"),
    (Unlink, "wk workspace unlink NAME"),
    (
        New,
        "wk task new ID [--kind KIND] [--owner NAME] [--parent ID] [--domain ID] [--related IDS] [--repos NAMES] [--task-copies NAMES]",
    ),
    (
        List,
        "wk task list [--archived] [--parent ID] [--kind KIND] [--query TEXT] [--domain DOMAIN] [--status planned|active|blocked|review|done]",
    ),
    (Show, "wk task show [ID] [--handoff] [--archived]"),
    (
        Update,
        "wk task update [ID] [--owner NAME] [--parent ID] [--domain ID] [--related IDS] [--repos NAMES] [--task-copies NAMES] [--next TEXT] [--status STATE] [--if-match REV] [--dry-run]",
    ),
    (Archive, "wk task archive ID"),
    (Restore, "wk task restore ID"),
    (RepoAdd, "wk repo add NAME OWNER/REPO"),
    (RepoRemove, "wk repo remove NAME"),
    (RepoList, "wk repo list [--task ID]"),
    (RepoPath, "wk repo path NAME [--task ID]"),
    (RepoStatus, "wk repo status [NAME] [--task ID]"),
    (Check, "wk check [--json] [--git]"),
    (CheckList, "wk check list"),
    (CheckRun, "wk check run NAME"),
];

pub(super) fn render(command: Command, lang: Language) -> String {
    let l = |en, zh| lang.text(en, zh);
    let mut text = String::new();
    match command {
        Help | View => {
            text.push_str(l(
                "Run wk for the current context. Use a type command such as wk task for its offline specification. The default is English. --lang auto follows the system.\n",
                "运行 wk 查看当前上下文。用类型命令（如 wk task）离线查阅规范。默认使用英语，--lang auto 跟随系统。\n",
            ));
            text.push_str(&super::spec::commands().collect::<Vec<_>>().join("  ·  "));
            text.push('\n');
        }
        Spec(spec) => {
            writeln!(text, "wk {} [--lang en|zh|auto] [--json]", spec.id).unwrap();
            text.push_str(l(
                "Run wk with this type alone for its offline specification.\n",
                "用 wk 加类型名离线查阅规范。\n",
            ));
        }
        _ => {}
    }

    for &(operation, syntax) in USAGE {
        let show = match command {
            Help | View => true,
            Spec(spec) => syntax.split_whitespace().nth(1) == Some(spec.id),
            Check => matches!(operation, Check | CheckList | CheckRun),
            _ => operation == command,
        };
        if show {
            writeln!(text, "{syntax}").unwrap();
        }
    }
    let note = guidance(command, lang);
    if !note.is_empty() {
        writeln!(text, "{note}").unwrap();
    }
    if command.writes() || command == CheckRun {
        text.push_str(l(
            "Conflicting --root values are rejected. An enabled --help cannot be disabled.\n",
            "拒绝冲突的 --root 值。已启用的 --help 不能关闭。\n",
        ));
    }
    append_options(&mut text, command, lang);
    text
}

fn guidance(command: Command, lang: Language) -> &'static str {
    let l = |en, zh| lang.text(en, zh);
    match command {
        Help | View => l(
            "Pass literal options as --owner=--dry-run or --next=--help. Writes reject conflicting --root or --if-match values. Do not disable --dry-run or --help after enabling it.",
            "若要写入选项文本，请用 --owner=--dry-run 或 --next=--help。写入时拒绝冲突的 --root 或 --if-match，已开启的 --dry-run 或 --help 不能在同一命令中关闭。",
        ),
        Spec(_) => "",
        TodoNew => l(
            "Save a local draft. Default to this workspace. Cross-workspace drafts include the source workspace ID.",
            "在本机保存草稿，默认归当前工作区。跨工作区草稿会记录来源工作区 ID。",
        ),
        TodoList => l(
            "List local drafts and cached Todos offline. By default show open and in_progress.",
            "离线列出草稿与缓存，默认显示 open 和 in_progress。",
        ),
        TodoShow => l(
            "Read the full local record, including completed and dismissed Todos.",
            "离线查看完整记录，包括已完成和已取消的待办。",
        ),
        TodoPublish => l(
            "Publish one record to WK_TODO_STORE. Review the destination and text before sharing.",
            "将一条待办发布到 WK_TODO_STORE。共享前核对目标和正文。",
        ),
        TodoPromote => l(
            "With approval, create a local planned task and mark the Todo in_progress. Published records are updated in Git.",
            "获准后在目标工作区创建本机计划任务并标为处理中。已发布的待办会同步更新到 Git。",
        ),
        TodoUpdate => l(
            "Change status, progress or result. Published edits go to Git immediately. No local task is required.",
            "更新状态、进展或结果，至少提供一项。已发布的记录会立即回写 Git，无需本机任务。",
        ),
        TodoRemove => l(
            "With explicit approval, delete one Todo, including its shared file if published. Tasks are preserved.",
            "明确获准后删除一条待办。已发布的同步删除共享文件。保留所有任务。",
        ),
        TodoSync => l(
            "Refresh incoming and outgoing Todos. Report changes, including completions and removals. Preserve drafts.",
            "从共享仓库刷新收到和发出的待办，报告变动，包括完成和删除。保留本机草稿。",
        ),
        Version => l(
            "Show the installed version offline.",
            "离线显示已安装版本。",
        ),
        Upgrade => l(
            "Use --check to query GitHub without installing. Run wk update only on explicit request. Review changes before allowing a major upgrade with --major.",
            "用 --check 查询 GitHub，不安装。仅在用户明确要求时运行 wk update。跨主版本前先查看变更，再用 --major 明确允许。",
        ),
        Find => l(
            "Search visible IDs and descriptions in this workspace. Omit QUERY to list matches of the selected type. Discovery grants no execution permission.",
            "在当前工作区的可见 ID 和简介中查找。省略关键词可列出指定类型的入口。发现资源不授予执行权限。",
        ),
        Check => l(
            "Read-only offline validation by default. Warnings exit 0. Errors exit 1 with the report. List external checks before authorizing a run.",
            "默认只读离线检查。仅有警告时退出 0，发现错误时输出报告并退出 1。先查看外部检查，获得授权后再运行。",
        ),
        CheckList => l(
            "List registered checks without running them.",
            "列出已登记的检查，不执行。",
        ),
        CheckRun => l(
            "Runs an external command at the workspace root. Review the configured command and obtain explicit authorization first.",
            "将在工作区根目录执行外部命令。先审阅配置中的命令并取得明确授权。",
        ),
        Init => l(
            "Initialize an existing directory. Keep existing guides and Git rules. By default use the directory name and generate a stable ID. Use --name=--help for literal option text. Conflicting --id values are rejected.",
            "初始化已有目录。保留已有指引和 Git 规则。默认取目录名并生成稳定 ID。若名称是选项文本，请用 --name=--help。不接受冲突的 --id。",
        ),
        Links => l(
            "List direct links. Use --tree for verified workspaces, descriptions and repository keys.",
            "列出直接关联及身份核验结果。用 --tree 查看多层关系、职责与仓库登记键。",
        ),
        Link => l(
            "Register a direct link to another workspace.",
            "登记另一工作区的直接关联。",
        ),
        Unlink => l(
            "Remove the named link and keep the target workspace.",
            "解除指定关联，保留目标工作区。",
        ),
        RepoAdd => l(
            "Register a repository identity without cloning it.",
            "登记仓库身份，不执行克隆。",
        ),
        RepoRemove => l(
            "Remove the registration after clearing task references and local mappings.",
            "解除任务引用和本机映射后撤销登记。",
        ),
        RepoList => l(
            "List registered repositories and checkout locations.",
            "列出登记仓库及副本位置。",
        ),
        RepoPath => l(
            "Locate the selected checkout. Stop if a required task copy is unavailable.",
            "定位选定副本。任务要求的副本不可用时停止。",
        ),
        RepoStatus => l(
            "Use local Git to inspect the selected checkouts.",
            "使用本机 Git 核验选定副本。",
        ),
        List => l(
            "Filter visible tasks. Combine filters to narrow the list.",
            "筛选可见任务。多个条件同时生效。",
        ),
        New => l(
            "Obtain authorization before creating a planned task. Its classification grants no permissions. Use --owner=--help for literal option text.",
            "获准后创建计划中的任务。分类不授予权限。若负责人是选项文本，请用 --owner=--help。",
        ),
        Show => l(
            "Use the current task when ID is omitted. Archived tasks require an ID.",
            "省略 ID 时读取当前任务。归档任务必须指定 ID。",
        ),
        Update => l(
            "Preview with --dry-run and commit with --if-match REV. Conflicting revisions are rejected. Use --next=--help for literal text. An enabled --dry-run cannot be disabled.",
            "先用 --dry-run 预览，再带 --if-match REV 提交。拒绝冲突的修订值。用 --next=--help 写入选项文本。已启用的 --dry-run 不能关闭。",
        ),
        Archive => l(
            "Move the whole task into the archive. Clear required checkouts first.",
            "整体归档任务。先迁出副本并解除副本要求。",
        ),
        Restore => l(
            "Restore the whole archived task without overwriting an active ID.",
            "整体恢复归档任务，不覆盖已有的活动任务。",
        ),
    }
}

fn append_options(text: &mut String, command: Command, lang: Language) {
    text.push_str(lang.text("\nOptions\n", "\n可用选项\n"));
    let mut option = |name: &str, en, zh| {
        writeln!(text, "  {name:<14} {}", lang.text(en, zh)).expect("writing to a string");
    };
    option("--help", "Show help", "显示帮助");
    option(
        "--lang",
        "Interface language (en, zh or auto to follow the system)",
        "界面语言（en、zh 或 auto 跟随系统）",
    );
    if !matches!(command, Upgrade | Spec(_) | Version) {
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
        Links => {
            option(
                "--tree",
                "Expand directed links offline",
                "离线展开有向工作区关联",
            );
            option(
                "--max-depth",
                "Link depth 0–8, default 3",
                "关联深度 0–8，默认 3",
            );
        }
        TodoNew => {
            option("--target", "Responsible workspace ID", "负责的工作区 ID");
            option("--title", "Single-line title", "单行标题");
            option("--background", "Shareable context", "可共享的背景");
            option("--expect", "Expected outcome", "预期结果");
            option(
                "--repos",
                "Comma-separated target repository keys",
                "目标工作区的仓库登记键，逗号分隔",
            );
        }
        TodoList => {
            option(
                "--archived",
                "Include only done and dismissed",
                "只列出 done 和 dismissed",
            );
            option(
                "--status",
                "Filter by exact status across both lists",
                "按状态精确查询，可直接查已归档状态",
            );
        }
        TodoPublish => option(
            "--dry-run",
            "Preview the destination and Markdown offline",
            "离线预览目标和 Markdown",
        ),
        TodoUpdate => {
            option(
                "--status",
                "Use open to reopen a Todo",
                "用 open 重新开放待办",
            );
            option(
                "--progress",
                "Replace the shareable handoff note",
                "替换可共享的进展说明",
            );
            option(
                "--result",
                "Replace the outcome or link",
                "替换结果或交付链接",
            );
        }
        TodoPromote => option("--task", "New local task ID", "新建的本机任务 ID"),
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
            option(
                "--kind",
                "Filter by task classification ID",
                "按任务分类 ID 筛选",
            );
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
}
