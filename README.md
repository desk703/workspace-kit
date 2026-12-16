# Workspace Kit

Desk 703 维护的跨平台命令行工具。人和 AI Agent 可以在同一个目录启动工作，通过 `wk prime` 了解有哪些任务正在进行、被什么阻塞、下一步做什么。图形客户端可读取同一份 JSON 结果。

适用于普通文件夹和 Git 仓库。任务保留为本地 Markdown 文件，配置可选。任务和指南查询可离线运行。仅仓库现场查询需要 Git，外部检查沿用项目自己的环境。

[配置与命令](docs/usage.md) · [客户端接入](docs/client.md) · [团队示例](examples/team) · [Desk 703 维护与版本](docs/maintenance.md)

## 先试一次

从本仓克隆构建需要 Go 1.25 或更高版本。已下载可执行文件时跳过构建步骤。仓库为私有，获取源码及 CI 构建包需要仓库读取权限。

```sh
git clone https://github.com/desk703/workspace-kit.git
cd workspace-kit
go build -o bin/ ./cmd/wk
```

macOS 或 Linux 在仓库根目录运行

```sh
./bin/wk prime --root examples/team
./bin/wk inspect --root examples/team
./bin/wk task list --root examples/team --json
```

Windows PowerShell 在仓库根目录运行

```powershell
.\bin\wk.exe prime --root examples/team
.\bin\wk.exe inspect --root examples/team
.\bin\wk.exe task list --root examples/team --json
```

示例中有一项等确认、一项已交付。`prime` 输出状态统计及待办摘要，`task list` 展开全部任务。`inspect` 列出指南、仓库路径、自定义 Skill 入口和检查命令。

## 让一个项目使用 wk

1. 选定同一版本的 `wk`，放到 PATH 或在本项目明确指定可执行文件的位置。可从 [Actions](https://github.com/desk703/workspace-kit/actions/workflows/test.yml) 的成功推送记录下载对应提交的构建包。核对 [校验和与平台](docs/maintenance.md)。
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

## 1.0 日常操作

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
