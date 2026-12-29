# 果园工作室 · 虚构交接练习

在 Kit 仓库根目录构建 `wk` 并加入 PATH。各组可单独启动。

```sh
wk --root examples/organization/company-root workspace list
wk --root examples/organization/company-root workspace list --tree --max-depth 3
(cd examples/organization/company-root/task/check-title && wk)
(cd examples/organization/app-workspace/task/resize && wk repo status)
(cd examples/organization/content-workspace/task/title && wk task show --handoff)
wk --root examples/organization/content-workspace workspace list
```

- 协调人可看见三个已核验的工作区。核对标题只读，父卡归档后子卡仍可继续。
- 应用组的两个任务共用仓库身份，独立副本尚未准备。应返回不可用。样例不要求下载任何仓库。
- 文案组通过 design 的身份找到 [第二版规格](design-workspace/task/layout/output/title.md)，按自己的授权判断。关联本身不会读取该交付物。
- 在临时副本用 `workspace-kit.local.json` 的 `links` 改变本机位置，分别试验目标移动、替换和不可用。自动回归在临时目录构造异常卡、隐藏仓库、受保护资料与真实 Git 工作树，保持样例可正常做结构检查。

应用组在 [workspace-kit.json](app-workspace/workspace-kit.json) 声明职责，关系树列出工作区及仓库登记。请在临时副本中练习[跨工作区待办](../../docs/usage.zh-CN.md#跨工作区待办)的发布、转卡和结果回写。
