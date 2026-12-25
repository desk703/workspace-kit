# 工作区规范

[English](workspace.md) · [首页](../README.zh-CN.md) · [使用指南](usage.zh-CN.md) · [JSON v2](client.zh-CN.md)

维护工作区时用这份文档核对文件和关系。**只建立实际需要的目录。** `wk check` 检查可以从文件确定的事实。业务结论、资料质量、是否获准执行由人和 Agent 核实。

## 工作区边界

[最小工作区](../examples/minimal)需要根标记 `workspace-kit.json`、协作指引 `AGENTS.md` 和共享背景目录 `context/`。README 可选。根指引建议说明如何运行 `wk`、何时复查、哪些操作需要授权。

| 位置 | 约定 |
| --- | --- |
| `context/` | 跨领域共享的环境、写作规范和工程约束。可用 AGENTS.md 导航 |
| `domains/<id>/AGENTS.md` | 一类专业问题的判断依据、术语和资料入口 |
| `skills/<id>/SKILL.md` | 如何完成工作、如何验收。专用脚本可放在技能内 |
| `tools/<id>/AGENTS.md` | 独立程序的用途、使用方法和执行条件 |
| `templates/task/<kind>/` | 新任务的初始文件 |
| `task/<id>/`、`archive/<id>/` | 活动和归档任务。每张卡配套 AGENTS.md 和 TASK.md |
| `repos/`、`local/` | 源码工作副本、本机运行数据。后者内部布局自定 |

## 领域与能力

**三个目录平级。** 名称表达领域归属，正文引用表达使用关系，任务卡表达本次工作涉及哪些领域。

| 关系 | 示例 | wk 如何处理 |
| --- | --- | --- |
| 任务 → 领域 | [任务卡](../examples/team/task/first-review/TASK.md)的 Domain 为 publishing，Related 为 research | 核对目录，优先预览主领域、关联领域和公共能力 |
| 能力 → 领域 | [research-verify](../examples/team/skills/research-verify/SKILL.md) 匹配 [research](../examples/team/domains/research/AGENTS.md) | 按完整前缀匹配最长已存在领域。如 order 和 order-risk 同时存在，order-risk-review 匹配 order-risk |
| 方法 → 工具 | 技能正文引用 [common-ratio](../examples/team/tools/common-ratio/AGENTS.md) | Agent 按需读取。同一工具可被多份技能引用，wk 不解析正文依赖或授权执行 |

ID 长度 1–80，使用小写 ASCII 字母、数字、短横线和下划线，以字母或数字开头。无短横线的能力 ID 和 `common-<name>` 表示公共能力。其他带短横线的能力 ID 必须匹配 `<已有领域>-<名称>`。旧名称 `code-review` 如果表示通用方法，可改为 `common-code-review` 并同步引用。

领域、技能和工具各用一个入口。只检查一级子目录，跳过隐藏和排除项，拒绝链接。文件头在前 4 KiB 内闭合，顶格写一行 `description`。SKILL.md 保留原生 `name`，wk 以目录 ID 为准。根和任务指引无需简介。

```markdown
---
description: 核对问卷比例，标明分母。
---

百分比保留一位小数。
```

简介最多展示 120 个字符。缺失或格式不支持时保留入口路径，不从正文猜测。已有工具只有 README 时补 AGENTS.md。

## 任务与模板

- 任务 ID 在活动和归档区之间唯一。子任务与父任务平级，仅在子卡填写 Parent，父链不能有环。新建任务或子任务均需明确授权。归档独立于状态，不级联，归档卡只读。
- [卡头](../examples/team/task/first-review/TASK.md)到首个顶格二级标题或代码围栏为止。标题、状态和类型必填。字段顶格且只出现一次，注释内字段不生效。支持 Status/当前状态、Kind/类型、Next/下一步、Owner/负责人、Parent/父任务、Domain/主领域、Related/关联领域、Repos/仓库、Task Copies/任务副本。状态为 planned、active、blocked、review、done。卡头上限 64 KiB，整卡 16 MiB。
- 用「目标」「范围与授权」「本轮工作」三个二级标题记录交接信息。授权缺失、重复、过长或混入代码块、引用及复杂注释时，回看原卡。不能从下一步推断授权。
- 默认 general 只生成双入口。dev 增加 docs、repos、test、local，debug 增加 docs、test、local，research 增加 docs、output、local。可选目录按需使用，生成的 local 带忽略规则。
- [自定义模板](../examples/team/templates/task/article)需要带标题和计划中状态的 TASK.md。AGENTS.md 可选，追加到基础指引。普通 UTF-8 文件随模板复制，`<task-id>` 会替换，空目录写入 directories.txt。最多 512 项、单文件 64 KiB、合计 4 MiB。拒绝链接、隐藏项、排除项、嵌套工作区标记和越界路径。模板不执行脚本。
- 同名模板覆盖内置起点，不改已有任务。预览、检查和建卡时核对父任务、领域、仓库及任务副本声明，无需提前检出。

## 共享与隔离

共享配置中的 id 标识工作区，显示名称可以更改。关联只核对对方共享标记和 ID，路径相对本工作区根。关联不展开对方的任务、能力或权限。

```json
{"schemaVersion":2,"id":"studio","name":"Studio","links":{"notes":{"id":"notes","path":"../notes"}},"exclude":["tmp*","private"]}
```

个人覆盖放在 `workspace-kit.local.json`，例如 `{"repositories":{"api":"../local-api"},"links":{"notes":"../my-notes"}}`。键需已登记。共享和本机 exclude 合并，对任意深度的单个文件名或目录名使用区分大小写的 Go `path.Match`，模式不含路径分隔符。加载配置后，wk 枚举时跳过、直接访问时拒绝。宿主、Git 和外部命令有各自的权限边界。

- 任务声明 Repos 后可用共享检出 `repos/api` 或个人映射。Task Copies 必须是 Repos 的子集，指定后只能用 `task/<id>/repos/api`。副本缺失、存在未声明副本或旧单数目录时停止定位。
- 参考[忽略规则](../examples/minimal/.gitignore)隔离个人映射、根和任务下的 local、repos，归档后同样适用。每个克隆有自己的数据，同一检出的使用者可看到同一份文件。Git 忽略规则不提供访问控制。

## 检查与修复

接管或调整结构时运行 `wk check --json`。先看路径和问题代码，核对建议，按授权修改，再运行同一检查。仅有警告时检查通过。Kit 不自动修复。

| 情况 | 结果 | 如何处理 |
| --- | --- | --- |
| 缺入口 `discovery.guide`、领域前缀错误 `capability.unknown-domain`、任务或模板引用失效 | 错误 | 核对原意，补入口或修正名称和引用。不要仅为消除报错新建领域 |
| 简介缺失或无效 `discovery.description` | 警告 | 补全或修正文件头 |
| 任务正文提到尚不存在的材料 `task.material` | 警告 | 核对路径或确认是未来交付物。只提示 docs、test、output、local 下的简单链接，不递归追踪 |
| Git 未忽略本机路径 `local.ignore` | 警告 | 核对团队规则及本机覆盖 |
| Git 已跟踪本机数据 `local.tracked` | 错误 | 私下核对索引。取消跟踪前先取得授权，保留本机副本 |

最后两项需在 Git 工作树内显式运行 `wk check --git --json`。它也检查已登记仓库和活动任务的检出。全局忽略规则可能因人而异，建议在新克隆复核。外部专项检查需另行选择并审阅命令。
