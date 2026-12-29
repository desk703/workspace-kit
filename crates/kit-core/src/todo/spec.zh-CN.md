# 记录与交接待办

Todo 保存发现的问题、归属和预期结果。Task 记录实际获准开展的工作。收到的文字不授予权限。

## 检查规则

标题和预期各用单行。目标工作区 ID 和可选仓库登记键遵循 Kit 命名规则。活动与归档区合计每条来源待办只能绑定一个任务。默认检查不扫描私有缓存或调用 Git。

## 建议

用 `wk workspace route` 比较职责。发布前核对目标、可见范围和内容。WK_TODO_STORE 指向受信任的私有 HTTPS Git 地址或裸仓库绝对路径。获准后只有认领副本可以转卡。执行前核对原卡和授权。不写入私有路径和凭据。

## 示例

编辑工作室可预览将发布到 studio/todo/td-review.md 的记录。实际 ID 由 CLI 生成。原任务卡可留在本机。

```markdown
---
id: td-review
workspaceId: studio
status: open
version: 0
---
# 核对问卷分母

标明统计人群并引用原始计数。
```

## 验证

查看 `wk todo list`、`wk todo show ID` 和 `wk check --json`。共享前预览 `wk todo publish ID --dry-run`。获准后用 `wk todo sync --pull` 刷新。验收通过后核对关联任务已完成，用 `wk todo sync --push ID` 回写状态。遇到冲突先核实再决定是否重试。
