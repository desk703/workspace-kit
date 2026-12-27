# 建立工作区和协作入口

工作区保存可接续的知识、能力和任务。根 AGENTS.md 告诉下一位 Agent 从哪里开始、何时停下确认。

## 检查规则

工作区规范要求可加载的 workspace-kit.json、普通文件 AGENTS.md 和真实目录 context/。配置无效可能阻止启动。根指引缺失是错误，空白是警告。其余对象按需建立。

## 建议

在已有目录先核对工作区边界。获准初始化后用 `wk workspace init --name Studio`，保留已有指引。用 Git 共享约定，把机器路径和缓存留在本机。避免在根指引重复维护能力清单。

## 示例

新团队可在 AGENTS.md 中写下最短的协作约定。

```markdown
先运行 wk 定位工作，用 wk find 查找能力，只读相关入口。
创建或调整对象前用 wk guide 查阅建议，改完用 wk check --json 复查。
建卡、执行工具或扩大范围前核对授权。
```

## 验证

运行 `wk --json` 核对 root 和 workspaceId，再运行 `wk check --json`。检查通过后仍需核对授权。
