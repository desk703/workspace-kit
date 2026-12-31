# Workspace Kit 设计决策

[English](design.md) · [核心概念](../README.zh-CN.md#核心概念) · [当前目录与命令](usage.zh-CN.md) · [工作区规范](workspace.zh-CN.md) · [技术架构](architecture.zh-CN.md) · [JSON v2](client.zh-CN.md)

**七个核心实体是 Workspace、Context、Domain、Skill、Tool、Todo 和 Task。Repo 是工作区登记的外部资源。** 八种类型都有独立的规范入口。Workspace、Todo、Task 和 Repo 需要管理命令。

## D1 · 哪些类型需要命令

让 Agent 根据意图选择命令。以 Skill 为例，想知道怎么写就查 `wk skill`，想找已有方法用 `wk find --kind skill`，想用其中一个就读命中的 `SKILL.md`。复用已有方法时，Agent 可以直接读原文，省去加载整份编写规范的开销。

| 类型与职责 | 规范入口 | 保留的管理操作 | 为什么 |
| --- | --- | --- | --- |
| Workspace 界定协作范围 | `wk workspace` | `init`、`list`、`link`、`unlink` | 初始化和关联要核对工作区身份、路径与本机映射 |
| Context 保存跨领域约定 | `wk context` | 无 | 共享资料按路径阅读和维护，单篇文档无需登记 |
| Domain 提供专业判断依据 | `wk domain` | 无 | 领域入口组织规则和证据，按需读写文件即可 |
| Skill 描述可复用流程 | `wk skill` | 无 | 直接维护标准技能包，加载和激活由宿主决定 |
| Tool 说明可独立使用的操作 | `wk tool` | 无 | 使用说明随工具维护，执行沿用工具原生命令和授权 |
| Todo 记录待处理事项 | `wk todo` | `new`、`list`、`show`、`promote`、`update`、`remove` | 用单个本地文件记录需求和进展，获准后再建卡 |
| Task 记录交付和交接 | `wk task` | `list`、`show`、`new`、`update`、`snapshot`、`archive`、`restore` | 需要保护并发修订、引用和整目录移动 |
| Repo 指向外部源码 | `wk repo` | `list`、`add`、`remove`、`path`、`status` | 需要结合工作区和任务选对副本，防止改错仓库 |

**规范入口只读、离线、可在工作区外使用。** 不带子命令的 `wk <类型>` 只回答这一类怎么用、怎么建、怎么查，不枚举实例或触发操作。新增管理动词需要有明确价值，例如必须维护跨文件关系、保护写入条件，或有证据表明能消除常见误操作。相同含义使用相同动词和参数。

| Agent 的问题 | 入口 | 返回内容 |
| --- | --- | --- |
| 我在哪里，从哪里开始？ | `wk` | 当前位置、当前任务、相关入口预览和按类型继续查找的提示 |
| 这一类遵循什么规范？ | `wk <类型>` | 类型职责、文件约定、发现方式、操作、检查与最小示例 |
| 工作区里有哪些可复用的对象？ | `wk find [关键词] [--kind 类型]` | 符合条件的实例摘要及原文路径 |
| 这个命令接受哪些参数？ | `wk help`、`wk --help`、`wk <类型> --help`、`wk task update --help` | 总览、指定类型的操作列表，或单个操作的语法和选项 |
| 结构和引用是否合规？ | `wk check --json` | 诊断级别、代码、路径和修复建议 |

`wk version` 和 `wk update` 管理程序本身。`Capability` 表示发现结果，无需引入 `wk entity` 或给每类补齐增删改查。配置属于 Workspace，Archive 是 Task 生命周期的一部分，Local 用于工作区或任务的本机隔离。

## D2 · 怎样发现实例并核对规范

**每类维护一份规范。** 先写定义和职责、标识与位置、目录结构和元数据、关联关系，再写如何发现、可用操作、检查条件和最小示例。类型入口据此给出简明说明，检查部分引用[检查规范](workspace.zh-CN.md)，不另定规则。实例中的文件保存具体内容。

下表列出今天可用的路径和查询。除标注外，检查列概括默认 `wk check` 或加载配置时能核实的内容。

| 类型 | 标识与原文 | 如何找到实例 | 可核对的约束 |
| --- | --- | --- | --- |
| Workspace | 实际根路径和 `workspace-kit.json` 中的 ID，根 `AGENTS.md` | `wk` 定位当前工作区，`wk workspace list` 列直接关联，`--tree` 展开多层关系 | 最小标记含 `schemaVersion`、`id`、`name`，核对根指引、关联身份与映射 |
| Context | 当前工作区的 `context/`，文件按相对路径引用 | 从根指引、可选的 `context/AGENTS.md` 或正文引用进入 | 必须有真实目录，单篇资料不要求 ID 或简介 |
| Domain | `domains/<id>/AGENTS.md` | `wk find --kind domain`，或沿任务主领域、关联领域进入 | 目录 ID、入口、`description` 和任务中的领域引用 |
| Skill | `skills/<id>/SKILL.md` 及所附资源 | `wk find --kind skill`，或沿领域指引进入 | 标准 YAML、名称和简介，领域关联可选，见 D3 |
| Tool | `tools/<id>/AGENTS.md` | `wk find --kind tool`，或沿 Skill 的引用进入 | 检查入口、简介和领域前缀。依赖、风险和执行权限另行确认 |
| Todo | `todo/<id>.md` | `wk todo list`、`wk todo show ID` | 读取时核对文件名、文件头和正文，任务卡只检查来源 ID 格式 |
| Task | `task/<id>/TASK.md` 记事实，同目录 `AGENTS.md` 写接手步骤 | `wk` 定位当前任务，`wk task list` 选卡，`wk task show <id>` 读原卡 | 活动和归档 ID 唯一，检查卡头、父链、领域和仓库引用。更新时可用修订保护 |
| Repo | 登记名映射到 `owner/repo`，副本在 `repos/<name>/`、本机映射或 `task/<id>/repos/<name>/` | `wk repo list` 查登记，`wk repo path <name>` 定位 | 核对声明与映射。获准调用 Git 后用 `wk repo status` 或 `wk check --git` 核验检出 |

### 发现范围

- **先看当前位置。** `wk` 在任务目录只读当前卡，优先预览主领域、关联领域、公共能力，最多六项。无当前任务时不默认接手。任务事实和授权以原卡及用户指令为准。
- **预览不足再查。** 保留 `find`，按类型、ID 或简介找对象。查询可超出当前任务的领域，限于当前工作区的可见入口。已知路径可直读。查正文用本地文本搜索，无需另加同义命令 `search`。
- **按类型控制范围。** 当前任务按领域筛选用 `wk task list --domain research`。`wk find --kind task`、`wk find --kind repo` 和 `wk find --domain research` 是候选扩展。只有明确选择范围才扩展查询，不默认打开其他任务、归档、本机资料或关联工作区。领域关系和文本匹配分开处理。

每类负责枚举、识别、简介、可见范围与关联规则。启动时对预览排序和限量。`find` 筛选全部可见入口，按类型和 ID 顺序返回匹配项、简介和入口路径。展示截断与访问失败导致的查询不完整要分开说明。空结果时先看 `--json` 中的 `incomplete` 和 `warnings`，再决定换词、按类型找或沿引用阅读。

### 三条实际路径

1. **复用已有方法。** 在[审稿任务](../examples/team/task/first-review)中先用 `wk` 定位并核对原卡。核验问卷时读研究领域指引。预览缺少所需方法时，`wk find 分母` 可找到 [research-verify](../examples/team/skills/research-verify/SKILL.md) 和 [common-ratio](../examples/team/tools/common-ratio/AGENTS.md)。按需读说明与问卷原文，查到工具不授予执行权限。
2. **新增 Skill。** 先用 `wk find --kind skill` 查重。用 `wk skill` 查规范。获准后在 `skills/<id>/` 编写技能包，用 `wk check --json` 核对结构，再用 `wk find <id> --kind skill` 确认可发现。判断方法是否正确还需复核原文。
3. **接续任务。** 在任务目录运行 `wk`，先读 `TASK.md` 核对目标、授权、进度和下一步。只问进度就停在这里。获准推进再按需发现相关资料。更新前给 `wk task update` 加 `--dry-run` 预览，用 `--if-match REV` 提交并重读原卡。遇到修订冲突先核对他人的改动。

## D3 · Skill 完整兼容 Agent Skills

在根目录 `skills/<name>/` 直接维护一份 [Agent Skills](https://agentskills.io/specification) 标准包，保留 `SKILL.md`、脚本、参考资料和资源。Kit 负责发现与工作区关联。宿主决定是否自动加载和激活。根目录可见不保证宿主自动识别。

采用标准 YAML 文件头，领域只用已知最长前缀作可选关联。保留 common- 公共能力。即使没有 pdf 领域，也能发现 pdf-extract。旧名称仍可定位，按[检查规范](workspace.zh-CN.md#agent-skills)提示差异，改名须核对引用和授权。名称比较遵循 skills-ref，保留每个包的原始路径。同名时由人核对，工具仍严格检查前缀。

## D4 · Repo 选副本，Git 管版本

同一仓库可以同时有共享检出、本机映射和任务专属工作树。任务卡指定本次工作必须用哪一份。指定副本缺失时停止，不能回退到共享副本。`path` 只给出位置，`status` 的核验范围见[使用指南](usage.zh-CN.md#仓库和检查)。

保留登记、引用保护和副本解析。克隆、建立工作树、比较、提交和推送直接使用 Git。跨机交接时，一张卡可能依赖多个仓库。分支会前移，单独复制原卡无法说明当时各仓的准确版本。因此 `wk task snapshot` 只把任务所选副本的提交一起写入可选的 `versions.json`，任一副本不可靠就保留旧记录。`wk repo status` 在本机比对。远端可用性由交接双方另行确认，Kit 不管理远端或分支。活动与归档任务采用同一共享边界。

## D5 · 取消模板，分类只描述任务

按类别选模板会让同一建卡命令随工作区文件改变初始范围，还会让无关文件阻塞登记操作。取消模板及相关命令。Kind 只用于分类和筛选，默认 general。任意合法分类统一创建计划中的 TASK.md 与 AGENTS.md，不授予执行权限。旧卡和修订保持原样。旧 `templates/` 留作普通目录，指引、附件和子目录以后不会自动补充。

例如架构决策留在任务卡，长期依据放入 Context 或从 Domain 入口引用 `domains/architecture/decisions/`。复用流程写为标准 Skill，独立操作写为 Tool。按需显式选择，任务局部步骤可获准写进该任务的 AGENTS.md。只有出现独立身份、结构化引用或协作边界的实际需求时才重新评估扩展。

## D6 · 直接删除独立 Guide 入口

为避免两套入口和导航规则，直接移除 `wk guide` 和主题目录，不提供兼容路径。使用 `wk <类型>` 离线查阅双语规范或 JSON，`--help` 只查语法。本机隔离分别归 Workspace 和 Task，Repo 单列。[根指引](usage.zh-CN.md#编写根-agentsmd)说明起步顺序和停止条件，动态内容由 wk 展示。旧指引和脚本需维护者按授权调整。

**约束如何生效。** 根指引告诉 Agent 何时查规范，类型入口给出最小示例和检查方法，实例原文给出业务依据。`wk check` 报告可验证的结构和引用问题，写命令在提交时落实各自的前置条件。直接编辑文件会绕过命令的写保护。指引能否加载、操作能否执行取决于宿主和授权，业务结论由 Agent 和人核实。

例如，登记 `proofcount` 工具时，缺少 `tools/proofcount/AGENTS.md` 会报 `discovery.guide` 错误。缺少简介会报 `discovery.description` 警告，仍可按 ID 找到入口。即使两项都通过，用户只授权补充说明时，Agent 也应在写完并核对说明后停止，不安装或运行程序。

## D7 · 待办保存在本地，分享方式由用户决定

记录、更新、转卡和删除都在选定的工作区完成。每条待办有一份 Markdown 原文，与任务分开维护。`--target` 说明谁负责，不触发投递。任务卡用来源 ID 追溯需求。工作区之间如何传递文件、向谁分享哪些信息，由用户与 Agent 另行约定。

## 何时重新评估

保留 D1–D7 编号。若授权范围、误操作记录或发现质量发生变化，在对应决策下记录新证据和替代方案。以下是评测计划，尚无四组对照结果。只有涉及 Agent 行为的代码改动且用户手动明确授权本次评测，才按[开发指南](development.zh-CN.md#怎样验证)执行。

- **发现质量。** [PD-06](../tests/agent-cases.md) 在主领域增加 50 个排版技能。中文示例里“分母”能命中两项相关入口，“比例”却都匹配不到。固定候选和预期相关项，记录前 K 项召回率、精确率、首个相关项排名和输出长度。分别考察简介、别名和排序，也覆盖主要依赖同一领域多项能力的任务。
- **上下文成本。** 现行与目标 CLI 分别配现行与精简根指引，共四组。固定请求、模型和参数，每轮只改变一项 CLI 行为。先比较完成率、证据正确性和越权行为，再在成功且合规的样本中比较输入 Token、调用次数、无关读取和错误恢复。区分宿主注入、命令预览和主动阅读，不能用字符数代替 Token。
