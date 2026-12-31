# 工作区规范 · wk check

[English](workspace.md) · [首页](../README.zh-CN.md) · [使用指南](usage.zh-CN.md) · [类型规范](usage.zh-CN.md#类型规范) · [JSON v2](client.zh-CN.md)

> **本文是 `wk check` 检查规则的唯一依据。** 检查条件、诊断和修复方式以本页中文规范为准，英文版同步翻译。设计取舍见[决策记录](design.zh-CN.md)。

## 检查与修复

运行 `wk check --json`。每条诊断给出 `path`、`code`、`level`、`message` 和 `suggestion`。Agent 按路径核对原文，在授权范围内修复，重复同一检查。

- **错误** `error` 表示结构或引用不可靠。检查完成后只要有错误即 `ok=false`，退出 1。
- **警告** `warning` 提示信息缺失或有风险。只有警告仍为 `ok=true`，退出 0。**不检查**的内容由人和 Agent 核对。
- 默认只读、离线，不执行 Git、工具、脚本或自动修复。配置加载失败时先处理启动错误，可能没有 JSON 报告。检查通过不代表获得执行授权。

## AGENTS.md 和 SKILL.md

### 每个位置检查什么

文件名按下表书写。必需入口必须是普通文件，不能用目录、软链接或 README 代替。领域、技能、工具、任务目录本身都可选，创建一个对象后才要求它的入口。

| 位置 | 缺失或类型错误 | 文件存在时检查什么 |
| --- | --- | --- |
| 根 `AGENTS.md` | 错误 `structure.invalid` | 自由 Markdown，无需文件头。空文件或仅含空白时警告 `guide.empty` |
| `task/<id>/AGENTS.md`、`archive/<id>/AGENTS.md` | 错误 `task.structure` | 同根指引。任务事实另查同目录的 `TASK.md` |
| `domains/<id>/AGENTS.md` | 错误 `discovery.guide` | 查下述简介。无需 `name`、`domain` |
| `tools/<id>/AGENTS.md` | 错误 `discovery.guide` | 查下述简介。无需声明命令或依赖 |
| `skills/<name>/SKILL.md` | 错误 `discovery.guide` | 按下述 Agent Skills 规则检查 YAML 元数据，宿主决定是否加载 |
| `context/AGENTS.md` 等导航 | 可选，缺失通过 | 不要求简介，不递归检查任意指引 |

根和任务指引应说明从哪里开始、何时确认权限。参见[根指引示例](usage.zh-CN.md#编写根-agentsmd)。`wk check` 不要求标题、章节顺序、关键词或特定语言。

### 简介怎样才合格

以下单行格式仅适用于领域和工具的 AGENTS.md。

```markdown
---
description: 核对问卷统计口径及引用来源。
---

核对回收数和发放数，保留调查时间。按需读取 survey.md。
```

1. 首行必须是单独的 `---`。不可有前置空行、BOM 或标题。结束行也必须单独写 `---`，在前 4096 字节内闭合。支持 LF 和 CRLF。
2. 头内恰好一行顶格、小写的 `description:`，使用英文冒号，冒号后建议加一个空格。值为单行 UTF-8 文本，去掉首尾空白和可选的成对单引号或双引号后非空，不含内部控制字符。其他字段不影响简介。
3. 不解析完整 YAML。未加引号的值不能以 `|`、`>`、`#`、`[` 或 `{` 开头。缩进续行不拼接，正文里的同名字段不补缺。
4. 不符合上述格式时给出 `warning / discovery.description`，保留发现路径，不猜测简介。有效简介超过 120 个字符只截断展示，不报错。只写合格文件头也能通过简介检查，正文能否指导使用由 Agent 判断。

| 改动 | 预期结果 | 如何修复 |
| --- | --- | --- |
| 工具只有 README | 错误 `discovery.guide`，前缀无效时另报 `capability.unknown-domain` | 补齐或迁移到正确入口 |
| 把 `description:` 写成 `Description:`、缩进、重复或使用多行块 | 警告 `discovery.description` | 在完整文件头内只留一条顶格单行简介 |
| 根指引只有自然语言且没有文件头 | 通过 | 无需添加元数据 |
| 技能目录为 `research-verify`，文件头写 `name: verify`，简介有效 | 警告 `skill.name` | 先核对目录和原生名称，保留正确 ID 并同步引用 |

### Agent Skills

[标准包](https://agentskills.io/specification)原样放在 `skills/<name>/`。SKILL.md 以 `---` 包围的 YAML 文件头开头，后接 Markdown。保留多行文本、脚本、参考资料和资源。只解析文件头（安全读取上限 1 MiB），不执行或遍历所附资源。

- 标准要求 `name` 与目录相同，1–64 个 Unicode 小写字母、无大小写文字、数字或短横线，首尾不能是短横线，不能连续。缺失、越界或不一致警告 `skill.name`。旧 Kit 合法 ID 仍按目录发现，先核对宿主和引用再决定改名。
- 按 [skills-ref 参考实现](https://github.com/agentskills/agentskills/blob/main/skills-ref/src/skills_ref/validator.py) 去掉 name 两端空白，对名称和目录名做 Unicode NFKC 归一化后校验长度、字符和一致性。Skill ID 搜索与领域前缀匹配也使用归一化值。排除规则、文件访问和返回路径均保留原名。多个可见入口归一化后同名时，每个入口警告 `skill.name`，查找保留各自的路径，须人工消歧。
- 必填 `description` 为非空文本，最多 1024 字符，可折行或使用块文本。缺失或无效警告 `discovery.description`。按完整简介匹配，显示最多 120 字符。
- 可选 `license`、实验性 `allowed-tools` 为字符串，`compatibility` 为 1–500 字符，`metadata` 为字符串到字符串的映射。文件头无法解析、超限或这些字段无效时警告 `skill.metadata`。按参考解析器的文本语义读取 YAML 标量。参考校验器仅识别上述六个顶层字段，额外的宿主字段警告 `skill.metadata`，保留原包及按 ID 发现能力。宿主决定是否加载。
- 工作区关联可选。保留 `common-` 公共约定，否则取最长已知完整领域前缀。未知前缀（如没有 pdf 领域的 `pdf-extract`）仍为公共能力。前缀歧义或拼写由人核实，正文可明确引用多个领域。

## 工作区边界

[最小工作区](../examples/minimal)除根指引外还需要 `workspace-kit.json` 和真实目录 `context/`。README 可选。`context/` 缺失，或已存在的 `repos/` 类型错误，报 `error / structure.invalid`。根 `todo/` 和 `local/` 存在时同样要求真实目录，不遍历内部数据。

- **加载前提。** 最小标记为 `{"schemaVersion":2,"id":"studio","name":"Studio"}`。共享配置和可选 `workspace-kit.local.json` 须为不超过 64 KiB 的普通 JSON 文件，拒绝未知字段和尾随数据。共享配置可用 `description` 声明工作区职责，并登记 `repositories`、`links`、`checks`、`exclude`。本机配置仅允许 `repositories`、`links`、`exclude`。
- **ID。** 除上述 Skill 外，工作区、对象、任务分类和登记键使用 `^[a-z0-9][a-z0-9_-]{0,79}$`，实际用作文件名时还须在本机有效。名称非空。仓库标识用 `owner/repo`。关联工作区使用不同于自身的 ID 和相对根目录的路径。外部检查需要非空说明和命令，须另行审阅并显式运行。
- **范围。** 合并共享和本机 `exclude`，逐层按单个名称区分大小写匹配。`*` 匹配任意数量的字符，`?` 匹配一个字符，`[a-z]` 表示范围，`[^a-z]` 表示不在此范围内。模式不含路径分隔符。枚举跳过隐藏和排除项，直接访问受保护路径会被拒绝。被跳过的对象未经验证。若排除项使工作副本无法唯一确定，定位源码时仍须停止。

## 领域与能力

| 检查条件 | 失败结果及处理 |
| --- | --- |
| `domains/`、`skills/`、`tools/` 只枚举一级对象目录。目录必须真实、ID 合法 | 错误 `discovery.directory`。修正路径或目录名。根下散放的文件、对象内部脚本不作为新对象 |
| 工具无短横线，或采用保留形式 `common-<名称>`，均为公共能力。其他名称须为 `<已有领域>-<名称>`，后缀须为有效 ID | 错误 `capability.unknown-domain`。核对拼写和归属。公共的 `code-review` 可改为 `common-code-review` 并同步引用 |
| 按最长完整前缀匹配。`order` 与 `order-risk` 并存时，`order-risk-review` 归 `order-risk` | 领域目录存在和入口合格分别判断。缺领域指引报 `discovery.guide`，不需要再建领域 |

工具前缀和入口分别检查。前缀无效但入口可读时仍查简介，入口不可读时不追加简介警告。归属无效的工具不参与结果和限定范围的预览。

领域决定判断依据，技能说明做法，工具提供独立操作。正文可用相对路径互相引用，检查不解析依赖或执行命令。`wk` 在工作区、领域和任务视图最多预览六条摘要，任务内按主领域、关联领域、公共能力排序。`wk find` 搜索可见入口。Agent 按需读原文，宿主决定是否自动加载技能。

## 任务

### TASK.md

以下是可通过卡头检查的最小任务卡。实际交接见[完整例子](../examples/team/task/first-review/TASK.md)。

```markdown
# 核对问卷比例

- 当前状态：进行中
- 类型：general
```

| 检查对象 | 判定条件 | 失败诊断 |
| --- | --- | --- |
| 任务目录 | `task/` 和 `archive/` 的一级 ID 合法且跨两区唯一。任务下 `docs/`、`test/`、`output/`、`repos/`、`local/` 可省略，存在时须为真实目录 | 错误 `task.structure` |
| 卡片 | 必须为普通 UTF-8 文件，最多 16 MiB。卡头最多 64 KiB，到首个顶格二级标题或代码围栏为止。需有非空的顶格 `# 标题`、有效状态和合法类型 ID | 错误 `task.card` |
| 字段 | 顶格写 `- 字段: 值`，兼容中文冒号。英文键不分大小写。同一字段含中英文别名只能出现一次。已知字段缩进、注释未闭合或与正文混写均无效。独立注释、未知字段和正文不补齐必填项 | 错误 `task.card` |
| 列表 | 多值用英文逗号分隔。每项 ID 合法，列表内不重复。主领域不能再列为关联领域，任务副本必须是仓库列表的子集 | 错误 `task.card` |
| 引用 | 父任务存在且无环，主领域和关联领域目录存在，仓库已登记。只在子任务填写父任务 ID | 错误 `task.reference` |
| 材料 | 活动和归档任务原卡的普通文本中，指向本任务 `docs/`、`test/`、`output/`、`local/` 的简单 Markdown 文件链接须指向普通文件。跳过代码、引用、注释、排除项和外部链接 | 警告 `task.material`，核对路径或确认是否为未来交付物 |

**材料链接。** 在同一行用 `[说明](docs/draft.md)`。可加 `./` 前缀和 `#片段`。每张卡按正文出现顺序核对，同一路径只查一次。只检查路径和文件类型，不跟随符号链接，不读取材料正文。

- 行首一至三个空格仍可写普通文本。跳过 `>` 引用行、四个空格或制表符缩进的代码、代码围栏和 HTML 注释。行内代码和注释只遮住自身。例如 ``执行 `wk` 后看 [草稿](docs/draft.md)`` 仍检查草稿，``示例 `[草稿](docs/draft.md)` 结束`` 中的链接不检查。
- 方括号必须成对，后接括号中的字面相对路径。`文字 ](docs/example.md)`、转义的 `\[示例](docs/example.md)` 和全角界符不构成链接。路径可含中文。跳过未完整闭合的链接、跨行链接和含查询参数或越界分量的路径。未闭合的行内代码略过本行余下部分，未闭合的围栏或注释略过后文直到闭合。
- 路径可以含 `[1]`、`(1)` 等文件名字符。前一链接残缺时，后面的完整链接仍须核对，无需用空格分隔。例如 `[未完](docs/草，见[定稿](docs/定稿.md)` 只核对 `docs/定稿.md`。

必填字段为 Status/当前状态、Kind/类型。可选 Next/下一步、Owner/负责人、Parent/父任务、Domain/主领域、Related/关联领域、Repos/仓库、Task Copies/任务副本、Source Todo/来源待办。状态接受 planned/计划中、active/进行中、blocked/受阻、review/待评审、done/已完成。

**交接边界。** 建议使用「目标」「范围与授权」「本轮工作」三个二级标题。缺段不导致结构检查失败。授权缺失或含糊时回看原卡，仍不清楚就先确认。新建任务和子任务须明确授权，归档卡只读。更新活动卡建议用 `--if-match` 防止覆盖他人修改。

### 可选的 versions.json

活动和归档任务都可以在 TASK.md 旁保存版本记录。文件缺省时沿用原有行为。默认 `wk check` 离线核对可见文件，格式错误、无法读取或与当前任务及登记不一致报错误 `task.versions`。先核对原卡和登记。仓库列表已变时，可在活动任务预览并重新记录。损坏的文件需先人工核实。

- 必须为不超过 64 KiB 的普通 UTF-8 JSON 文件。`schemaVersion` 为 1，`repositories` 的键与任务的非空仓库列表一致。禁止重复键和未知字段。
- 每项的 `id` 与登记的 `owner/repo` 一致。`base` 和 `commit` 为相同长度的完整小写十六进制 Git 对象 ID（40 或 64 位，非全零）。可选 `branch` 是非空分支名，不得以斜杠开头或含空格、冒号、反斜杠和控制字符，分离 HEAD 时省略。
- 检查不核对远端、对象存在性或本机是否位于目标版本。获准后用 `wk repo status --task ID` 比对本机。版本不同不影响其他任务或历史归档的有效性。

### 统一建卡

`wk task new ID` 只创建计划中的 TASK.md 和接手指引 AGENTS.md，默认无执行授权。`--kind` 是分类 ID，默认 `general`，无需登记。`wk task list --kind prd` 精确筛选。分类不决定目录、附件或流程。按授权另建所需材料。旧 `templates/` 作为普通用户目录保留，检查和登记均不解释其内容。

## 共享与隔离

活动和归档任务采用相同的共享边界。新工作区允许 Git 跟踪任务卡、接手指引、版本记录和选定的文本材料。把二进制附件、缓存和本机证据留在各自的 `local/`。默认忽略规则额外过滤常见附件，检查只核对下表中的本机路径，不检查附件内容或自动发布。保留已有工作区的忽略规则。

修改登记只替换共享配置，保持权限、原有检查和排除规则。关联目标从工作区根解析，保存相对路径和不同于自身的目标 ID。只读取对端共享标记。解除关联前先移除对应本机映射。撤销仓库登记须完整核实活动卡、归档卡与本机映射。若仍被引用或不能查全，停止撤销。登记操作不创建、删除或移动工作副本。

仅显式运行 `wk check run NAME` 才执行配置中对应的参数列表。工作目录为已核实的工作区根。不拼接 shell 字符串，输出和非零退出码透传，拒绝 `--json`。`wk check list` 只显示名称和说明。

| 检查范围 | 条件 | 失败诊断 |
| --- | --- | --- |
| 默认 | 本机覆盖只能使用已登记的仓库和关联键 | 错误 `workspace.mapping` |
| 默认 | 关联目标的共享标记可读且 ID 一致，不展开对方任务或能力 | 错误 `workspace.link` |
| 默认 | 活动任务禁止旧 `repo/` 或未声明的副本。声明副本不要求提前检出，定位时不得回退到共享检出 | 错误 `task.structure` |
| 仅 `--git` | 已登记仓库和活动任务所需副本可用且身份匹配。指定副本只用 `task/<id>/repos/<名称>` | 错误 `repository.unavailable` |
| 仅 `--git` | Git 工作树和索引能安全核验 | 执行失败报错误 `local.git`。无工作树或排除 `.git` 时警告 `local.skipped` |
| 仅 `--git` | [本机路径](../examples/minimal/.gitignore)未被跟踪且有忽略规则。包括本机配置和根、活动任务、归档任务的 local 及 repos | 已跟踪报错误 `local.tracked`，未忽略时警告 `local.ignore` |

本机数据布局由工具决定。Git 忽略不提供访问控制。删除、更改跟踪或处理敏感数据前先确认。授权后用 `wk check --git --json` 复查。

**维护顺序。** 先对齐检查条件、正反例和诊断级别，再改实现、示例和 Rust 回归用例。已有规则明确时直接修复偏差并补用例。执行回归须遵守[开发指南的授权规则](development.zh-CN.md#怎样验证)。

## Todo 与工作区关系

- 共享标记中的可选 `description` 为单行职责说明。非空时不得仅含空白或包含控制字符。无效配置在加载时拒绝。例子见[应用组](../examples/organization/app-workspace/workspace-kit.json)。`wk workspace list --tree` 仅展开核验通过的有向关联，标记重复、截断、身份不符和不可用的节点。直接关联的检查规则不变。
- 任务卡头的可选 `Source Todo` / `来源待办` 必须是合法 ID，格式错误报 `task.card`。此字段只供追溯。相同来源可以对应多张任务卡，原待办已删除也不影响任务。
- 待办在工作区根的 `todo/<id>.md`，与 `task/` 平级。每条待办是一个 UTF-8 普通文件，最多 64 KiB。默认检查仅核对可选目录的类型。待办命令读取时核对文件名与 YAML 文件头的 ID、状态、工作区 ID、可选来源和仓库键。工作区字段只供参考。done 和 dismissed 按状态归档，文件留在原路径。
