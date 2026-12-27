# 内置指引与编写标准

[English](guide.md) · [使用指南](usage.zh-CN.md) · [工作区规范](workspace.zh-CN.md) · [JSON v2](client.zh-CN.md)

在任意目录运行 `wk guide --lang zh` 查看主题。需要接入工具时，只读 `wk guide tool --lang zh`。下表链接到随程序发布的原文。

| 主题 | 适用场景 | 相关检查依据 |
| --- | --- | --- |
| [workspace](../crates/wk-cli/guides/workspace.zh-CN.md) | 建立工作区和协作入口 | [工作区边界](workspace.zh-CN.md#工作区边界) |
| [context](../crates/wk-cli/guides/context.zh-CN.md) | 整理团队共享知识 | [入口文件](workspace.zh-CN.md#agentsmd-和-skillmd) |
| [domain](../crates/wk-cli/guides/domain.zh-CN.md) | 确定专业判断的依据 | [领域与能力](workspace.zh-CN.md#领域与能力) |
| [skill](../crates/wk-cli/guides/skill.zh-CN.md) | 编写可复用的工作方法 | [入口文件](workspace.zh-CN.md#agentsmd-和-skillmd) |
| [tool](../crates/wk-cli/guides/tool.zh-CN.md) | 接入可独立使用的工具 | [领域与能力](workspace.zh-CN.md#领域与能力) |
| [task](../crates/wk-cli/guides/task.zh-CN.md) | 创建和交接一次工作 | [任务与模板](workspace.zh-CN.md#任务与模板) |
| [local](../crates/wk-cli/guides/local.zh-CN.md) | 隔离本机路径和运行数据 | [共享与隔离](workspace.zh-CN.md#共享与隔离) |

## 维护边界

[工作区规范](workspace.zh-CN.md)是 `wk check` 的唯一依据。错误会导致检查失败，警告提示风险。建议由团队按需选用，省略建议不增加任何诊断。阅读指引不会授予操作权限。

以下要求适用于 Kit 仓库的指引作者。工作区可以自行组织材料，无需复制这些章节。

## 每个主题怎样写

1. **定位。** 首行用一级标题概括要办的事，供目录直接显示。开头用一小段划清职责和相邻对象的边界。
2. **检查规则。** 只摘要上表相关规则，准确区分错误、警告和未检查的内容。规则变化先更新工作区规范。
3. **建议。** 给出最小可行做法、适用条件和常见误区。涉及外部程序时区分准备、操作和各自的授权。避免假定所有团队使用同一套工具。
4. **示例。** 写明相对路径和前提，用一个标为 markdown 的代码块给出可复制的虚构文件内容。沿用审稿示例，不引入真实数据或凭据。
5. **验证。** 给出只读检查和预期结果，说明仍需人工判断的事项。操作示例须写明授权前提。

## 怎样验收

- 同步维护[中英文源文件](../crates/wk-cli/guides)。新增主题时更新[内置目录](../crates/wk-cli/src/guide.rs)、本页和英文版、[回归用例](../crates/wk-cli/tests/queries/guide.rs)。编译时直接嵌入原文。
- 在[开发回归](development.zh-CN.md)中核对双语主题、章节、示例命令、文本与 JSON、离线访问及错误处理。在临时工作区中用实际示例检查发现和交接，再人工核对语义和授权边界。
- 按[独立 Agent 验收](../tests/agent-cases.md)检查新旧工作区能否自主找到所需指引。只问用户目标，避免提示命令或答案。
