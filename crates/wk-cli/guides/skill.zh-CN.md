# 编写可复用的工作方法

Skill 说明何时使用一套步骤、如何判断和何时验收。领域提供依据，工具负责独立操作。

## 检查规则

工作区规范要求 `skills/<id>/SKILL.md` 为普通文件。用无短横线的 ID 或 common- 前缀表示公共能力，其他名称用已有领域 ID 加短横线和有效后缀。缺入口或错误的领域前缀是错误。文件头在前 4096 字节内闭合。单行 description 缺失或无效、可识别的 name 与 ID 不符会警告。

## 建议

先用 `wk find --kind skill` 查重。写清输入、判断步骤、停止条件和交付证据。按需引用领域指引和工具说明，避免复制工具帮助或假定已获执行授权。

## 示例

已有 research 领域时，在 skills/research-verify/SKILL.md 中记录方法。

```markdown
---
name: research-verify
description: 对照问卷原文核实百分比的分母。
---

按 domains/research/AGENTS.md 核对原始计数。缺少分母时停止并说明缺口。
参考 tools/common-ratio/AGENTS.md 标注比例，给出带来源的改写建议。
```

## 验证

用 `wk find research-verify --kind skill --json` 和 `wk check --json` 核对入口。用一例资料完整和一例缺失的输入复核步骤与停止条件。
