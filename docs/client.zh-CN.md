# 客户端接入 · JSON v1

[English](client.md) · **简体中文** · [返回首页](../README.zh-CN.md)

CLI 是 Agent 和图形客户端的公共接口。客户端选定工具版本，直接启动进程并逐项传入参数。指定当前工作区根，保留带空格或非 ASCII 字符的路径。

```sh
wk version --json
wk prime --root "Example Studio" --json
wk task list --root "Example Studio" --json
wk inspect --root "Example Studio" --json
```

JSON 命令成功时退出码为 0，标准输出是一个 UTF-8 JSON 对象。工作区读写失败通常返回 1，参数错误返回 2。失败诊断写到标准错误。`skill check` 校验失败时也可返回结构化报告。`check run` 直接转发子进程的输出和正常退出码，不提供 JSON 模式。

界面语言只影响终端提示和标准错误。对相同的工作区和输入，`--lang` 和 `WK_LANG` 不改变 JSON 内容。状态仍用 `review` 等固定值，任务正文和自定义描述保留原文。1.2 起，`startup`、`instructions`、`handoff` 等内置说明统一用英文。客户端按字段和状态值判断，避免匹配提示文字。

## 任务数据

在仓库根运行 `wk prime --root examples/team --json` 可得到以下数据（节选），字段顺序可变。

```json
{
  "schemaVersion": 1,
  "workspace": "Example Studio",
  "tasksDir": "work",
  "guide": "workflow/guide.md",
  "counts": {"active":0,"blocked":0,"review":1,"planned":0,"done":1,"unknown":0},
  "tasks": [
    {
      "id": "first-review",
      "path": "work/first-review/TASK.md",
      "title": "确认第一期选题",
      "status": "review",
      "next": "编辑确认选题范围"
    }
  ]
}
```

- `counts` 覆盖当前扫描范围的全部卡片。`prime` 最多展示五条可跟进项，`task list` 包含全部摘要。空数组可能表示所有任务都已完成或需核对。
- 0.2 起，成功查询也可能附带 `warnings` 字符串数组。单卡错误保留卡片路径并计入 `unknown`，显式配置的目录缺失时提示检查路径。客户端应显示警告并保留其余结果。
- 按需字段包括 `guide` 和 `next`。完成或无法判断状态时省略下一步。状态定义见[配置与命令](usage.zh-CN.md)。
- `inspect` 返回 `workspace`、`tasksDir`、可选的 `workflow`、`guide`、`taskTemplate`、`repositoryManifest` 和 `exclude`，`skills` 路径数组、`repositories` 和 `checks` 映射。检查只代表可选操作，不应自动执行。
- `version` 返回 `version` 字符串。`init` 和 `task new` 分别返回 `path` 和 `task`。所有 JSON 响应都带 `schemaVersion`，与 CLI 版本分别演进。忽略新增字段，遇到不支持的协议版本时保留原视图并提示。

## 1.0 新增字段与命令

查询仍使用 `schemaVersion: 1`。`prime`、`task list` 和 `inspect` 增加 `root` 和 `version`。`prime` 增加 `startup`，`inspect` 标明 `config`、`skillsDir`、`routes`。`workflow` 返回 `topic`、`instructions` 与本仓入口。筛选只影响 `tasks`，不改变 `counts`。

`task prime`、`task show` 和 `task update` 均返回 `root`、`task`、`local` 与 `revision`（原始字节的 SHA-256）。

- `task prime` 按需返回 `header`、`current`、`related`、`sections`、`resume`、`handoff` 和 `warnings`。
- `task show` 返回 `body`。
- `task update --dry-run` 返回原版本号和候选正文。保存时用 `--if-match` 传入刚读取的版本号，提交成功后会返回新版本号。

`skill list` 和 `skill check` 提供 `skills`、`routes` 和 `issues`，校验存在问题时返回报告并以 1 退出。`skill new` 和 `skill show` 提供 `skill` 对象。

`repo list` 和 `repo status` 提供 `repositories` 数组，包含 `declared`、`path`、`mapped` 及可选的现场字段。`repo path` 提供 `path` 与 `repository`。

## 1.1 任务定位与子任务

保持 `schemaVersion: 1`。默认 `prime` 和 `task list` 的 `tasks` 与 `counts` 仍只覆盖主任务。用 `task list --parent first-review` 取直属子任务，响应额外带 `parentId`，计数仅覆盖这个父任务下的子卡。`tasksDir` 仍为工作区配置的目录。筛选不改变计数。

任务对象可附带字符串 `parentId`、`kind`、`owner`。子任务的 `id` 是完整查找键。在示例工作区的 `work/first-review/subtask/sources` 目录运行 `wk prime --json`，返回的 `context` 包含以下字段（节选）。

```json
{
  "state": "resolved",
  "config": "workspace-kit.json",
  "workflow": "workflow/team.json",
  "guide": "workflow/guide.md",
  "rules": ["AGENTS.md"],
  "task": {
    "id": "first-review/sources",
    "parentId": "first-review",
    "path": "work/first-review/subtask/sources/TASK.md",
    "title": "核对选题来源",
    "kind": "research",
    "owner": "资料编辑",
    "status": "active",
    "next": "补齐第二项的出处"
  },
  "parentPath": "work/first-review/TASK.md",
  "local": "work/first-review/subtask/sources/local"
}
```

- `resolved` 同时带原卡 `revision`。当前任务独立于前五条摘要，即使已完成也可定位。`none` 表示没有当前任务，`unresolved` 附带 `reason` 表示无法安全定位。后两者都没有 `task`，不要从摘要列表猜测目标。
- `config` 为配置文件名或 `defaults`。`rules` 按从根到当前目录的顺序列出，`routes` 为 Skill 选择表。单卡 `task prime` 在响应顶层提供同类入口，规则以目标卡目录为准。可选的 `resume` 指向同目录 NEXT.md，`local` 是约定的资料路径，手工建卡时可能尚不存在。
- 按 `root` 和 `task.path` 区分对象，用完整 `task.id` 作为命令参数，勿用 ID 拼文件路径或只传末段。子卡详情另附 `parentPath`。提交时同时传工作区、完整 ID 和该卡的 revision。内容相同的两张卡可能具有相同 revision。
- 原有主任务和配置无需迁移。旧版不能解析复合 ID，且可能从子任务目录推断出父任务。启用子任务前升级写入端到 1.1 或更高版本。旧版 `prime` 缺少 `context` 时按无法定位处理。

## 客户端

以工作区根和卡片相对路径匹配当前会话。目录名是当前检出中的查找键，不能代替客户端的稳定会话 ID。工作进度取自任务卡。置顶、归档、会话恢复、Worktree 修复和本机授权继续由客户端管理。完成任务不触发目录搬移。

切换工作区后丢弃上个根的迟到响应。执行失败时保留上次成功数据并标注过期，避免把读取故障显示成任务清空。客户端应保留直接打开原文件的能力。

此文定义调用方式。客户端实际集成和体验验收由各自项目完成。
