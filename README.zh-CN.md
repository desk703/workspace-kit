# Workspace Kit

[English](README.md) · **简体中文**

**换个会话，也能接着上次的任务做。** [Desk 703](https://github.com/desk703) 的跨平台命令行工具 `wk` 让人和 AI Agent 共用本地 Markdown 任务卡。运行 `wk prime`，就能看到哪些任务还在进行、卡在哪里、下一步要做什么。

普通文件夹和 Git 仓库都能用。读取任务无需联网，也无需先配置服务。图形客户端可以通过 `--json` 读取同一份记录。

[配置与命令](docs/usage.zh-CN.md) · [客户端接入](docs/client.zh-CN.md) · [团队示例](examples/team) · [升级说明](docs/changes.zh-CN.md) · [维护指南](docs/maintenance.zh-CN.md)

## 先试一次

使用 Go 1.25 或更高版本从 `main` 构建。以下示例使用仓库自带的虚构任务。

```sh
git clone https://github.com/desk703/workspace-kit.git
cd workspace-kit
go build -o bin/ ./cmd/wk
```

macOS 或 Linux 在仓库根目录运行

```sh
./bin/wk prime --root examples/team --lang zh
./bin/wk inspect --root examples/team --lang zh
./bin/wk task list --root examples/team --json
```

Windows PowerShell 在仓库根目录运行

```powershell
.\bin\wk.exe prime --root examples/team --lang zh
.\bin\wk.exe inspect --root examples/team --lang zh
.\bin\wk.exe task list --root examples/team --json
```

示例中有一项等确认、一项已交付。你会在 `prime` 的摘要里看到这条待办。

```text
[待评审] "work/first-review/TASK.md"  确认第一期选题  → 编辑确认选题范围
```

这行来自[选题任务卡](examples/team/work/first-review/TASK.md)。团队把「等确认」映射成了 `review`。用 `task list` 查看全部主任务，用 `inspect` 找到指南、仓库路径、自定义 Skill 入口和检查命令。

中文样例和[英文样例](examples/team-en)使用相同的任务 ID。

## 切换命令行语言

`wk` 默认跟随系统。中文环境显示简体中文，其他环境或无法识别时显示英文。试试在同一张任务卡上切换提示语言。

```sh
./bin/wk prime --root examples/team --lang en
./bin/wk prime --root examples/team --lang zh
```

`--lang` 只影响这一次运行。想固定用英文，可在终端设置 `WK_LANG=en`。任务原文和 `--json` 输出不随界面语言改变。[查看语言设置](docs/usage.zh-CN.md#界面语言)。

## 让一个项目使用 wk

1. 选定同一版本的 `wk`，放到 PATH 或在本项目明确指定可执行文件的位置。可以按上面的步骤在本机编译，或使用维护者[本地打包并校验](docs/maintenance.zh-CN.md)的对应平台版本。
2. 在目标目录运行 `wk prime`。默认读取 `task/<id>/TASK.md`。要换目录、沿用本地状态名或声明检查命令，参考 [workspace-kit.json](examples/team/workspace-kit.json)。
3. 在项目的 `AGENTS.md` 加一段简短约定。启动时 Agent 通过该指令发现 wk。

> 从本仓运行 `wk prime`，按需查看 `wk workflow` 的公共方法。遵守本仓专业规则与操作限制。工具不可用时直接读任务卡与本仓指南。

同一个工具可以用于多个互相独立的工作区。每个项目只维护自己的配置和工作方法。公共工具的修复与升级统一回到本仓。

## 复用现有目录

已有模板和直属仓清单时，在根目录的 `workspace-kit.json` 或共用工作流文件中指定路径。按需保留字段。

```json
{
  "schemaVersion": 1,
  "taskTemplate": "templates/task/TASK.md",
  "repositoryManifest": "workspace.json",
  "exclude": ["tmp*"]
}
```

先用 `wk inspect` 核对模板、仓库和排除规则，再用 `wk task list` 看待核对的旧卡。两条命令都只读。之后 `wk task new first-review` 会沿用模板，初始状态为计划中。[示例](examples/team/workflow/team.json) 演示了在共享配置中一次声明这些字段的做法。

## 主任务和子任务

根目录的摘要仍然只统计主任务。示例中的 `first-review` 有两项可独立交接的工作。运行下面的只读命令，查看各自的状态和下一步。

```sh
./bin/wk task list --root examples/team --parent first-review
./bin/wk task prime first-review/sources --root examples/team --handoff
```

从已配置工作区的子任务或资料目录启动，先用 `wk prime` 核对当前 ID、任务卡、父任务和规则入口。定位成功后可用 `wk task prime` 查看本轮工作。新建子任务的命令示例是 `wk task new survey/sources --kind research`，其中 `survey` 必须是已有的主任务。类型由工作区自行定义。详见[定位和写入规则](docs/usage.zh-CN.md#任务定位和子任务)。

使用子任务前先把会省略任务 ID 的写入端升级到 1.1。旧版在子目录可能把父任务当作当前任务。

## 日常操作

```sh
wk workflow task
wk task list --status review
wk task prime first-review --handoff
wk task update first-review --status active --next "复核交付件" --dry-run
wk skill list
wk repo status
```

在已配置的工作区或其子目录执行，试用可给每条命令加 `--root examples/team`。先核对输出的根路径。确认更新时去掉 `--dry-run`，用 `--if-match` 传入刚读取的 revision。业务内容直接维护原卡。交接只输出摘要，不复制材料或创建会话。

`wk workflow`、`wk workflow task`、`wk workflow skill` 和 `wk workflow review` 随二进制交付。采用方共用同一可执行文件时，替换它即可更新通用方法。每台机器独立选版本，建议保留上一版以便回退。升级不会改动用户配置、业务模板、旧卡或专业限制。原有 v0.2 配置可直接使用。
