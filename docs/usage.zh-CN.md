# 使用指南

[English](usage.md) · [首页](../README.zh-CN.md) · [工作区规范](workspace.zh-CN.md) · [JSON v2](client.zh-CN.md)

## 安装 wk

从 [GitHub Releases](https://github.com/desk703/workspace-kit/releases) 下载匹配平台和架构的压缩包，对照 `SHA256SUMS` 核对后解压。将 `wk` 或 `wk.exe` 所在目录加入 Agent 的 PATH，在其终端运行 `wk version` 验证。

也可在源码根目录使用 Rust 1.89 或更高版本运行 `cargo build --release --locked -p wk-cli`。程序位于 `target/release/wk`，Windows 下为 `wk.exe`。将程序所在目录的完整路径加入 PATH。源码构建显示 dev，不参与升级。程序版本与 JSON 格式版本相互独立。

## 从哪里开始

运行 `wk`，查找最近的 workspace-kit.json，遇 Git 仓或工作树边界停止。从嵌套仓库访问外层任务时，用 `--root DIR` 指定工作区根并写明任务 ID。用 `wk --help` 查命令，位置参数写在选项前。

默认英文，`WK_LANG=zh` 切到中文。仅 auto 模式依次参考 LC_ALL、LC_MESSAGES、LANG 和系统地区。单次 `--lang en|zh|auto` 优先于 WK_LANG，不翻译已有文件。

## 版本与升级

- 初始化或新建任务后，获准联网的 Agent 可单独运行一次 `wk update --check --json` 查询 GitHub Latest。超时 5 秒，不发送工作区数据。有新版时提醒，查询失败不影响原任务。日常命令不检查更新。
- 用 `wk update --check [--json]` 查询。开发构建离线回答。指定工作区根、显式关闭 `--check` 或同时要求查询和跨主版本升级均为用法错误。仅查询支持 JSON。
- 用户明确要求后才运行 `wk update`。程序校验官方压缩包的 SHA-256、内容和版本，仅替换当前程序。跨主版本须先查看发行说明并获同意，再加 `--major`。不允许降级。安装目录只读时手动安装。
- 校验可检测下载损坏，无法识别压缩包与校验清单被同时替换的情况。

## 建立或接管工作区

- 新目录运行 `wk workspace init --name Studio`，可加 `--id studio` 指定稳定 ID。保留已有指引和 Git 规则，拒绝覆盖已有配置。空的 context/ 会生成 .gitkeep，随仓库提交即可保留。
- 已有工作区运行 `wk`，遵循 AGENTS.md。接管时用 `wk check --json` 检查，按授权修复并复查。Git 隔离和诊断见[检查与修复](workspace.zh-CN.md#检查与修复)。
- 用 `wk workspace link notes ../notes` 关联另一个已初始化的工作区。`wk workspace list` 列出直接关联，`wk workspace unlink notes` 只解除关联。

## 发现领域与能力

在[审稿任务](../examples/team/task/first-review)目录运行 `wk` 查看授权范围和相关入口。`wk find 问卷` 按 ID 或简介搜索，`wk find --kind tool --json` 只列工具。可选类型为 domain、skill、tool。新增入口时查阅[命名和文件头规则](workspace.zh-CN.md#领域与能力)。

## 创建或调整工作区对象

`wk guide` 离线列出主题，`wk guide tool --lang zh` 只展示工具指引。可在初始化之前使用。新建工作区时，默认根指引会提示何时查阅。已有工作区保留原文件，从 `wk` 的命令导航也能找到入口。

例如，先用 `wk find --kind tool` 查重，再参考[工具指引](../crates/wk-cli/guides/tool.zh-CN.md)编写入口。确认授权后创建文件，用 `wk check --json` 检查结构，再用 `wk find` 核对可发现性。指引不会创建对象、安装工具或授权执行。任务仍通过 `wk task templates` 和 `wk task new` 建立。

[查看全部主题和编写标准](guide.zh-CN.md)

## 任务

获准建卡后，用 `wk task templates` 选择起点。以下示例演示建卡、交接和更新预览。

```sh
wk task new export --kind dev
wk task new verify --kind research --parent export
wk task list --parent export --kind research
wk task show verify --handoff --json
wk task update verify --status active --next "核对原始材料" --dry-run
```

任务目录内 show 和 update 可省略 ID。用 `wk task show` 看原卡，核对授权。正式更新时用 `--if-match REV` 提交上次读取的 revision，防止覆盖新版本。传空值可解除引用。参数见 `wk task update --help`，文件格式见[任务与模板](workspace.zh-CN.md#任务与模板)。

用 `wk task archive verify` 归档，`wk task list --archived` 查找，`wk task restore verify` 恢复。移动前通过 Git 妥善迁出工作副本，再用 `--task-copies ""` 清除要求。Kit 也检查隐藏路径。嵌套工作区、链接、Git 管理信息（含裸仓库和独立管理目录）或无法核对的内容可阻止移动。先查 `git worktree list` 和 `git status` 再重试。

## 仓库和检查

用 `wk repo add api example/api` 登记仓库。需要独立副本时，执行 `wk task update export --repos api --task-copies api` 记录要求，另行准备[指定副本](workspace.zh-CN.md#共享与隔离)。

- `wk repo path api` 只定位。编辑前用 `wk repo status --task export` 核对分支和版本。任务目录内的 list、path、status 默认沿用当前任务。Git 核对 origin 的 owner/repo 后缀，不能据此认证服务器身份。上游差异取自本机引用。
- `wk repo remove api` 只撤销登记。先解除活动卡、归档卡、模板卡头和本机映射中的引用。清单不完整时停止撤销。
- `wk check --git` 增加检出核验。`wk check list` 列出外部检查。审阅命令后，显式运行 `wk check run NAME` 才会在工作区根执行选定命令。

## 共享已有工作区

1. 新工作区在空目录执行 `wk workspace init`。已有工作区直接核对工作区 ID、仓库和关联，按需配置本机路径。
2. 模板放在 `templates/task/<kind>/`。任务使用工作区内唯一的平铺 ID，父子关系写入 Parent。逐卡核对状态、授权、引用、证据和实际副本。通过 Git 安排工作树，勿手搬管理文件。
3. 任务仅留本机时忽略 `/task/` 和 `/archive/`。共享任务时同时提交 AGENTS.md、TASK.md 和必要的父卡，排除私人材料和检出。用 `git check-ignore -v`、`git ls-files` 核实范围。忽略规则不会取消已有跟踪。
4. 按 [JSON v2](client.zh-CN.md) 更新脚本，在干净检出执行 `wk check` 并试做交接。
