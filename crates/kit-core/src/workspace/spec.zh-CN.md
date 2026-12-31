# 建立工作区和协作入口

工作区保存可接续的知识、能力和任务。根 AGENTS.md 告诉下一位 Agent 从哪里开始、何时停下确认。

## 检查规则

工作区规范要求可加载的 workspace-kit.json、普通文件 AGENTS.md 和真实目录 context/。配置无效可能阻止启动。根指引缺失是错误，空白是警告。其余对象按需建立。

## 建议

用 `wk workspace list --tree` 查看职责、仓库登记及多层关系，按需用 `--max-depth` 限深。在共享标记中可用 description 声明职责。根据工作目标选择负责方。

核对物理根和工作区 ID。获准后在已有目录用 `wk workspace init --name Studio` 初始化，保留已有指引和忽略文件。最小共享标记为 `{"schemaVersion":2,"id":"studio","name":"Studio"}`。ID 用 1–80 个小写英文字母、数字、下划线或短横线，以字母或数字开头。可登记 repositories、links、checks、exclude。用 `wk workspace list` 查直接关联，获准后用 link 或 unlink 调整。关联不授予权限。

workspace-kit.local.json 只保存已登记的路径映射及排除规则。local/ 保存本机缓存，repos/ 保存检出。已有目录必须真实。默认检查不遍历本机数据。获准后用 `wk check --git --json` 核对隔离，跟踪本机资料是错误，缺忽略规则会警告，local.skipped 表示未核验。Git 忽略无法保护访问权限或取消已有跟踪。

新工作区的 task/ 与 archive/ 采用同一规则。按授权用 Git 分享任务卡、指引、可选版本记录和文本材料。常见附件默认忽略，二进制文件和本机证据应放入 local/。已有工作区须单独审阅旧文件及忽略规则。

## 示例

新团队可在 AGENTS.md 中写下最短的协作约定。

```markdown
先运行 wk 定位工作，用 wk find 查找能力，只读相关入口。
有当前任务先核对 TASK.md，未选定时不默认接手。咨询、讨论、审阅保持只读。
创建或调整对象前用 wk <类型> 查规范，改完用 wk check --json 复查。
建卡、建子任务、运行外部工具或扩大范围前须明确授权。
```

## 验证

运行 `wk --json` 核对 root 和 workspaceId，再运行 `wk check --json`。检查通过后仍需核对授权。
