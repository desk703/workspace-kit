# 记录与交接待办

Todo 记录问题、目标工作区、预期和可共享的进展与结果。Task 在执行环境里记录授权和工作细节。待办文字不授予任何权限。

## 检查规则

标题用一行。目标、来源和仓库登记键遵循 Kit 的 ID 规则。文件头与路径一致。默认检查只验证任务卡的可选来源 ID 格式，不读取私有缓存或连接 Git。不同环境可以分别建卡。

## 建议

用 `wk workspace list --tree` 看职责，由 Agent 判断归属。只要求记录时停在本机草稿。跨工作区草稿含来源 ID。两端用 WK_TODO_STORE 指定同一个受信任的私有 HTTPS Git 仓库或本机裸仓库绝对路径。发布前审阅目标和正文。已发布的待办在转卡、更新和删除时立即写回 Git。只写可共享内容。

## 示例

共享文件 studio/todo/td-review.md 的示例。实际 ID 由程序生成。

```markdown
---
id: td-review
workspaceId: studio
sourceWorkspaceId: research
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

用实际待办 ID 替换 ID。提出方执行前三步，获准共享后再发布。接手方在目标工作区从 sync 开始，核对原文和本地指引，获准后才转卡。执行和验收后再回写结果。

```sh
wk workspace list --tree --json
wk todo new --target studio --title "Survey review" --expect "Cite the source count"
wk todo publish ID --dry-run
wk todo publish ID
wk todo sync
wk todo list
wk todo show ID
wk todo promote ID --task review
wk todo update ID --progress "Checked the count"
wk todo update ID --status done --result "Reviewed in PR 12"
wk todo list --archived
```

## 验证

用 `wk check --json` 核对工作区。用 `wk todo show ID` 确认本机内容，提出方用 `wk todo sync` 核对共享结果。open 和 in_progress 默认展示。done 和 dismissed 留在原路径，改回 open 即可重开。只有明确要求删除时才用 `wk todo remove ID`，已发布的记录也会从共享分支移除。任务和归档卡均保留。
