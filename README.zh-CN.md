# Workspace Kit

[English](README.md) · 简体中文

**换一个 Agent，不用重讲昨天的工作。** Workspace Kit 用本地文件保存任务、知识和可复用的方法。命令行工具 `wk` 从当前目录定位工作，给出相关入口，检查文件结构和引用。团队可以用 Git 共享选定的材料，无需额外服务。

[安装 wk](docs/usage.zh-CN.md#安装-wk) · [目录与命令](docs/usage.zh-CN.md) · [设计决策](docs/design.zh-CN.md)

## 快速开始

安装好 `wk` 后，在源码仓库根目录运行下面三条查询，试一次只读交接。

```sh
cd examples/team/task/first-review/docs
wk --lang zh
wk task show
wk find 问卷
```

即使从 `docs/` 开始，`wk` 也能找到最近的工作区和当前任务。对照[任务原卡](examples/team/task/first-review/TASK.md)，接手者应该知道要核对第二章的数字，只能核对来源、给出建议，未经批准不能发布。仅询问进度时，到这里就可以停下。

如果要核验数字，沿[研究领域](examples/team/domains/research/AGENTS.md)找到[核验方法](examples/team/skills/research-verify/SKILL.md)，再查[问卷原文](examples/team/domains/research/survey.md)。发出 60 份、收回 40 份，其中 30 份要求增加案例。稿件写的是“受访者”，所以分母应取 40。工具能计算比例，统计口径由原始证据决定。

## 核心概念

用“下一次工作还能复用什么”来决定把信息放在哪里。

| 概念 | 回答的问题 | 审稿示例 |
| --- | --- | --- |
| Workspace 工作区 | 哪些人和 Agent 在什么范围内协作？ | [编辑工作室](examples/team)的身份、入口与约定 |
| Context 共享知识 | 跨领域共用哪些约定？ | [数字表述要保留日期和口径](examples/team/context/voice.md) |
| Domain 领域 | 这类问题依据什么判断？ | 出版领域管发布范围，研究领域管统计依据 |
| Skill 技能 | 同类工作按哪些步骤做，如何验收？ | 核对计数、分母和引用来源 |
| Tool 工具 | 哪项操作可以独立复用？ | [按计数和总数换算比例](examples/team/tools/common-ratio/AGENTS.md) |
| Task 任务 | 这次交付什么，获准做到哪一步，停在哪里？ | 第一期稿件的审阅结论、证据与下一步 |

一项任务可以关联多个领域，领域之间可以共用工具。获准推进时，把本轮结果写回任务卡。反复出现的判断和做法再整理到领域或技能中。

## 从哪里继续

| 你要做的事 | 入口 |
| --- | --- |
| 建立或接管工作区，编写 `AGENTS.md`，选择命令 | [使用指南](docs/usage.zh-CN.md) · [最小工作区](examples/minimal) · [跨团队交接](examples/organization) |
| 排查 `wk check` 的诊断 | [工作区规范](docs/workspace.zh-CN.md) |
| 接入脚本或 Rust 客户端 | [JSON v2 和调用约定](docs/client.zh-CN.md) · [kit-core](crates/kit-core) |
| 了解取舍、提议改动或验证实现 | [设计决策与待验证项](docs/design.zh-CN.md) · [开发与验收](docs/development.zh-CN.md) |
