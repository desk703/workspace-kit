# 确定专业判断的依据

领域解释一类问题应依据哪些定义、规则和证据。重复的操作步骤交给 Skill，可独立执行的操作交给 Tool。

## 检查规则

工作区规范要求 `domains/<id>/` 使用合法 ID、真实目录和普通文件 AGENTS.md。缺入口是错误，单行 description 缺失或无效是警告。文件头须在前 4096 字节内闭合。

## 建议

先用 `wk find --kind domain` 查重。围绕问题划分领域，说明适用边界、权威来源和冲突处理方式。用相对路径引用方法，避免复制原始资料。任务可关联主领域和其他相关领域。

## 示例

在 domains/research/AGENTS.md 中说明调查口径。

```markdown
---
description: 核对问卷原始记录和统计人群。
---

引用问卷前核对 survey.md 中的调查日期和发放数。
如果回收数缺失，暂停计算并向调查负责人核实。
```

## 验证

运行 `wk find research --kind domain --json` 和 `wk check --json`，再人工确认引用的资料支持判断。
