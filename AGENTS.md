# Workspace Kit

本文件指导 Kit 源码仓库的开发。用户工作区的默认指引见[初始化指引](crates/kit-core/src/workspace/workspace.zh-CN.txt)。

先读 [README](README.zh-CN.md) 和[开发指南](docs/development.zh-CN.md)。调整概念、命令或发现行为前，查[设计决策](docs/design.zh-CN.md)及重新评估条件，再按[技术架构](docs/architecture.zh-CN.md)定位模块。仅在明确授权后建立正式任务或子任务。

- [检查规范](docs/workspace.zh-CN.md)是 `wk check` 的唯一依据。规则变化先对齐双语规范，再改实现、示例和回归用例。八种类型的编写说明只维护在对应模块的 [spec 文件](docs/usage.zh-CN.md#类型规范)中，CLI 编译时嵌入。
- 保持查询只读、离线。待办只维护当前工作区的 Markdown 文件。只有明确选择才调用本机 Git 或受信任的外部检查。复用官方示例，所有写入测试都在虚构的临时副本中执行。
- 同步中英文文档、示例和 JSON 契约。变更测试预期时说明行为依据。提交标题及正文使用英文。

## 验证与授权

- 纯文档改动（含 README、设计记录和仓库指引）只核对差异、链接和中英文一致性。无需申请或执行回归。
- 只有改动影响 Agent 行为的代码时，才评估回归需求，例如启动、发现、指引加载、授权或任务交接。确有需要时先说明原因、命令或用例及范围，等用户针对本次回归手动明确授权。未授权就不跑，不阻塞交付。要求开发、提交或更新 MR 均不含回归授权。
- 程序回归、[独立 Agent 验收](tests/agent-cases.md)和 A/B 评测分别按授权范围执行。会间接运行回归的验证和打包命令遵守同一规则。发布另需授权。具体命令与结果记录见[开发指南](docs/development.zh-CN.md#怎样验证)。
