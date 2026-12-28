# 编写可复用的工作方法

Skill 说明何时使用一套步骤、如何判断和何时验收。领域提供依据，工具负责独立操作。

## 检查规则

直接在 `skills/<name>/` 维护一份 [Agent Skills](https://agentskills.io/specification) 包。必须有普通文件 SKILL.md，缺失报错。开头用两行 --- 包围 YAML，后接 Markdown。必填 name 与目录同名，1–64 个 Unicode 小写或无大小写字母、数字或短横线，短横线不能连续或位于首尾。必填 description 为 1–1024 字符的非空文本，可多行，说明用途和使用条件。

保留可选字符串 license、compatibility（1–500 字符）、allowed-tools（实验性，空格分隔）及字符串映射 metadata。Kit 对名称、简介和元数据问题分别警告 skill.name、discovery.description、skill.metadata，按目录仍可定位。只读文件头，上限 1 MiB。保留 scripts/、references/、assets/ 等资源，按需用相对路径引用。Kit 按 skills-ref 用 NFKC 比较名称，遇到额外顶层字段会警告。可移植的扩展信息放入 metadata。归一化后同名时逐一核对原始路径再选择。宿主决定加载和激活，发现和字段声明不授予执行权。

领域关联可选。保留 common- 公共前缀，其余取已知最长完整前缀。order 和 order-risk 并存时 order-risk-review 关联后者。没有 pdf 领域也可用 pdf-extract。核对重名、歧义和拼写，旧名称改动前检查引用。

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

用 `wk find research-verify --kind skill --json` 和 `wk check --json` 核对入口。获准后用一例资料完整和一例缺失的输入复核步骤与停止条件。
