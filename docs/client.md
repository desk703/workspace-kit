# 客户端接入 · JSON v1

CLI 是 Agent 和图形客户端的公共接口。客户端选定工具版本，直接启动进程并逐项传入参数。指定当前工作区根，保留带空格或非 ASCII 字符的路径。

```sh
wk version --json
wk prime --root "Example Studio" --json
wk task list --root "Example Studio" --json
wk inspect --root "Example Studio" --json
```

成功时退出码为 0，标准输出是一个 UTF-8 JSON 对象。工作区读取、写入或外部命令失败返回 1，参数错误返回 2。失败诊断写标准错误。只在成功时解码 JSON。检查命令直接转发子进程输出，不提供 JSON 模式。

## 任务数据

在仓库根运行 `wk prime --root examples/team --json` 可得到以下数据，字段顺序可变。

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

- `counts` 总是覆盖全部已发现卡片。`prime` 最多展示五条可跟进项，`task list` 包含全部摘要。空数组可能表示所有任务都已完成或需核对。
- 0.2 起，成功查询也可能附带 `warnings` 字符串数组。单卡错误保留卡片路径并计入 `unknown`，显式配置的目录缺失时提示检查路径。客户端应显示警告并保留其余结果。
- 按需字段包括 `guide` 和 `next`。完成或无法判断状态时省略下一步。状态定义见[配置与命令](usage.md)。
- `inspect` 返回 `workspace`、`tasksDir`、可选的 `workflow`、`guide`、`taskTemplate`、`repositoryManifest` 和 `exclude`，`skills` 路径数组、`repositories` 和 `checks` 映射。检查只代表可选操作，不应自动执行。
- `version` 返回 `version` 字符串。`init` 和 `task new` 分别返回 `path` 和 `task`。所有 JSON 响应都带 `schemaVersion`，与 CLI 版本分别演进。忽略新增字段，遇到不支持的协议版本时保留原视图并提示。

## 1.0 新增字段与命令

查询仍使用 schemaVersion 1。prime、task list 和 inspect 增加 root 和 version。prime 增加 startup，inspect 标明 config、skillsDir、routes。workflow 返回 topic、instructions 与本仓入口。筛选只影响 tasks，不改变 counts。

task prime、show 和 update 均返回 root、task、local 与 revision（原始字节的 SHA-256）。prime 按需返回 header、current、related、sections、resume、handoff 和 warnings。show 返回 body。update 提交时返回新 revision，预览时返回原 revision 与候选 body。提交传 --if-match 防止覆盖旧快照。

skill list 和 check 提供 skills、routes 和 issues，校验存在问题时返回报告并以 1 退出。skill new 和 show 提供 skill 对象。repo list 和 status 提供 repositories 数组，包含 declared、path、mapped 及可选的现场字段。repo path 提供 path 与 repository。check run 透传程序的标准输出、错误与正常退出码，不支持 --json。

## 客户端

以工作区根和卡片相对路径匹配当前会话。目录名是当前检出中的查找键，不能代替客户端的稳定会话 ID。工作进度取自任务卡。置顶、归档、会话恢复、Worktree 修复和本机授权继续由客户端管理。完成任务不触发目录搬移。

切换工作区后丢弃上个根的迟到响应。执行失败时保留上次成功数据并标注过期，避免把读取故障显示成任务清空。客户端应保留直接打开原文件的能力。

此文定义调用方式。客户端实际集成和体验验收由各自项目完成。
