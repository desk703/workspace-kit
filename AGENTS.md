# Workspace Kit

本文件指导 Kit 源码仓库的开发。用户工作区的默认指引见[初始化模板](crates/kit-core/src/workspace.zh-CN.txt)。

先读 [README](README.zh-CN.md) 和[开发指南](docs/development.zh-CN.md)。调整概念、命令或发现行为前，查[设计决策](docs/design.zh-CN.md)及重新评估条件。仅在明确授权后建立正式任务或子任务。

- [检查规范](docs/workspace.zh-CN.md)是 `wk check` 的唯一依据。规则变化先对齐规范，再改实现、示例和回归用例。
- 从源码根直接运行 `cargo test --workspace --locked`。交付前运行 `cargo xtask verify --regression`，检查失败、跳过和观察项。打包用 `sh scripts/build.sh`，发布须另行授权。
- 每次开发完成后，主 Agent 必须按 [Subagent 验收用例](tests/agent-cases.md) 选例实跑。每例新开一个不继承开发对话的 Subagent，只给运行条件和用户请求。主 Agent 核对读取记录和结论，交付时列出用例编号、结果和未验证项。发现漏测时按[补充规范](tests/agent-cases.md#后续如何补充)加例并实跑。
- 保持查询只读、离线。只有明确选择才调用本机 Git 或受信任的外部检查。复用官方示例，所有写入测试都在虚构的临时副本中执行。
- 同步中英文文档、示例和 JSON 契约。变更测试预期时单独说明行为依据和两版结果。提交标题及正文使用英文。
