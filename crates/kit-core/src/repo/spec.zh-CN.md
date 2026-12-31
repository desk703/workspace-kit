# 登记仓库和选择副本

Repo 是登记的外部资源。workspace-kit.json 中 repositories 将登记名映射到 owner/repo，workspace-kit.local.json 只在本机覆盖路径。

## 检查规则

未登记的本机映射或任务引用报错。任务卡 Task Copies 是 Repos 的子集。指定副本只用 task/<id>/repos/<name>/，缺失时停止。检查允许先声明后检出。撤销登记前须完整查清活动卡、归档卡和本机映射并解除引用。

## 建议

用 `wk repo list` 查登记，`wk repo path api` 查路径。共享检出默认在 repos/api/。核对实际仓库、分支和权限。获准后用 add 或 remove 调整登记，检出、工作树、比较、提交和推送使用 Git。检出不随工作区提交。

任务有 versions.json 时，`wk repo status --task review` 分别报告本机状态和提交比对结果。改动、缺失、身份不符或版本不同都需先核对。按完整提交号查找，分支仅供参考。不会自动切换副本或核验远端。

## 示例

在任务 task/review/TASK.md 卡头声明已登记的 api。授权登记命令为 `wk repo add api example/api`。

```markdown
- Repos: api
- Task Copies: api
```

## 验证

先用 `wk check --json` 检查结构。获准调用 Git 后用 `wk repo status --task review` 或 `wk check --git` 核验。路径和 origin 后缀不能证明服务器身份。
