# 记录本地待办

每条待办用一个 Markdown 文件记录需求、预期、进展和结果。根目录下的 todo/ 与 task/ 平级。任务卡单独记录执行授权和证据。待办文字不授予权限。

## 检查规则

标题用一行。文件名与 YAML 文件头的 ID 一致。工作区、来源和仓库键遵循 Kit 的 ID 规则。文件是 UTF-8 普通文件，最多 64 KiB。默认检查只核对可选目录类型和任务卡的来源 ID 格式。待办命令读取时检查原文。

## 建议

只要求记录时，创建本地待办后即可停止。需要确认职责时可用 `wk workspace list --tree`。`--target` 只标注负责的工作区。所有操作都留在当前工作区。是否分享及如何传递另由用户决定。转为任务前核对原文和本机指引，取得明确建卡授权。

## 示例

工作区 studio 的 todo/td-review.md 示例如下。新建时由程序生成 ID。

```markdown
---
id: td-review
workspaceId: studio
status: open
---
# 核对问卷分母

## 背景

摘要和原表使用了不同数字。

## 预期

标明统计人群并引用原始计数。

## 进展

## 结果
```

把 ID 换成实际待办 ID。按授权选择操作，转卡后任务处于计划中，执行授权留空。

```sh
wk todo new --title "核对问卷分母" --expect "引用原始计数"
wk todo list
wk todo show ID
wk todo promote ID --task review
wk todo update ID --progress "已核对计数"
wk todo update ID --status done --result "已确认分母为回收问卷数"
wk todo list --archived
```

## 验证

用 `wk check --json` 核对工作区，用 `wk todo show ID` 核对本地原文。默认列出 open 和 in_progress。done 和 dismissed 保留原路径，改回 open 可重开。仅在明确要求删除时使用 `wk todo remove ID`，活动任务和归档任务均保留。
