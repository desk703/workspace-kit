# Workspace Kit

Desk 703 维护的跨平台命令行工具。人和 AI Agent 可以在同一个目录启动工作，通过 `wk prime` 了解有哪些任务正在进行、被什么阻塞、下一步做什么。图形客户端可读取同一份 JSON 结果。

适用于普通文件夹和 Git 仓库。任务保留为本地 Markdown 文件，配置可选。运行查询时无需网络、数据库、后台服务或语言运行环境。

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

> 从项目根运行 `wk prime`，按请求读对应任务卡。需要工作流和 Skill 入口时运行 `wk inspect`。查看历史用 `wk task list`。wk 不可用时直接读取任务卡。只有明确需要且已核对来源时，才执行配置中的外部检查。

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

## 0.2 的边界

- 支持查询、显式创建配置和任务、列出 Skill 文件与声明的仓库、运行单个指定检查。
- 修改进度时直接编辑原卡。旧卡状态不明确时显示 `unknown`，保留原文等待核对。
- 已有项目无需迁移目录。wk 不修改其他工具的清单、Agent 设置、会话、归档和 Git 工作树。
- 客户端集成通过命令行和 JSON 完成。当前未捆绑图形客户端，也不会自动向其他仓库同步文件。
