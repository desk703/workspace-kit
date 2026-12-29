# 技术架构

[English](architecture.md) · [设计决策 D1–D6](design.zh-CN.md) · [检查规范](workspace.zh-CN.md) · [客户端契约](client.zh-CN.md) · [开发指南](development.zh-CN.md)

Workspace Kit 在选定工作区内操作文件。Rust 客户端可以直接调用 [kit-core](../crates/kit-core/src/lib.rs)，得到有类型的数据、诊断与错误。[wk-cli](../crates/wk-cli/src/) 解析参数、选择语言、调度操作、渲染文本或 JSON v2 并设置退出码。`wk-release` 维护共享发布规则，`xtask` 提供维护工具。定义工作区类型不依赖这两个 crate。

## 规则放在哪里

```text
crates/kit-core/src/
  workspace/      mod.rs, init.rs, links.rs, workspace.*.txt
  context/        mod.rs
  domain/         mod.rs
  skill/          mod.rs
  tool/           mod.rs
  todo/           mod.rs, record.rs, cache.rs, sync.rs
  routing.rs
  task/           mod.rs, card.rs, summary.rs, inventory.rs, lifecycle.rs, materials.rs, task.*.txt
  repo/           mod.rs
  scan.rs         discovery.rs   view.rs          validation.rs
  config.rs       registration.rs                 git.rs
  files.rs        files/{unix,windows}.rs         error.rs         language.rs
```

八个目录各自维护 `spec.md` 和 `spec.zh-CN.md`，作为[编写规范](usage.zh-CN.md#类型规范)。[spec.rs](../crates/wk-cli/src/spec.rs) 编译时嵌入原文，文本和 JSON 共用。即便指定根目录，裸类型命令也在定位工作区之前返回。帮助说明语法，[工作区规范](workspace.zh-CN.md)定义检查依据，客户端契约定义传输格式。根目录和任务的 AGENTS 文件说明何时查阅原文。

| 归属 | 职责和依赖 |
| --- | --- |
| Workspace | 就近发现标记，持有根与当前位置的身份，初始化文件，解析直接关联，检查工作区布局。配置模块读取共享和本机设置。关联与仓库登记共用登记模块串行写入。 |
| Context | 要求真实的共享目录，文档按路径和引用访问。 |
| Domain | 枚举目录 ID 与 AGENTS 入口，提供目录查询和最长完整前缀匹配。 |
| Skill | 识别标准 Agent Skills 包，解析 YAML，推断可选领域关联。宿主加载原包。 |
| Tool | 独立维护公共和领域命名规则，与 Domain 复用精简的 AGENTS 简介读取逻辑。 |
| Todo | 保存目标和认领关系，记录本机待同步内容，核对任务绑定，协调共享记录。CLI 为 `TodoStore` 提供 Git 实现。 |
| Task | 解析、编辑卡片，提取交接摘要，筛选清单，校验引用，建卡与移动任务，检查材料引用。归档使用同一卡片格式。 |
| Repo | 登记外部资源，定位映射，选择要求的副本。缺少任务指定副本时停止。克隆、工作树与历史操作交给 Git。 |

前七类是协作实体，Repo 标识外部依赖。Local 在工作区和任务两级隔离本机数据。Capability 表示其中三类的发现结果。文档、标准包与任务保留各自的生命周期。

## 从目录到查询结果

1. `Workspace::open` 显式选择根，`discover` 从当前位置查找。两者通过目录句柄和标记确定边界。后续操作用 `checked_config` 检测根、来源路径或配置变化。直接查询同样遵守排除项和工作区边界。
2. `scan.rs` 只枚举一层。各类型确定目录、合法名称、入口文件和归属。`Workspace::catalog` 汇总候选项和问题。目录缺少 SKILL.md 时留下带路径的访问问题。文件可读时，元数据仍可能解析失败。保留这些状态，检查时才能分别解释原因。
3. `Workspace::view` 沿当前位置列出适用的 AGENTS 路径，只为当前活动卡提取摘要。根和领域索引最多列出十二个领域入口。任务预览依次考虑主领域、按卡片顺序的相关领域和公共条目，同一优先级内轮流挑选不同类型，选出至多六条后再读取简介。截断设置 `moreCapabilities`，访问失败给出警告。启动不枚举其他任务、归档卡、私有内容或关联工作区。
4. `Workspace::find` 按类型在选定工作区内匹配可见 ID 和简介。缺少有效简介时仍可能返回 ID。判断空结果前检查是否有访问问题。Skill 模块仅用 NFKC 做比较，筛选范围并应用排除规则后再检查重名，保留所有可见的原始路径。已知路径可以直接阅读。任务清单、仓库定位和直接关联各有专用查询。

例如，`pdf-extract` 默认公共，出现可见的 `pdf` 领域后可与它关联。多个匹配时取最长领域，`common-` 保持公共。Kit 不改写原包。Skill 读取有分隔符的 YAML 卡头，设 1 MiB 读取上限，不遍历资源。解析失败或超限时检查给出警告，仍可按 ID 定位。Domain 和 Tool 沿用前 4 KiB 中的单行简介。发现不授予执行权限。

## 检查与引用

`wk check` 调用 `Workspace::check`。[validation.rs](../crates/kit-core/src/validation.rs) 协调工作区、上下文、登记、发现目录、任务和直接关联的检查，结束前复核身份。枚举问题和类型元数据问题转为含路径、代码和级别的诊断。未通过发现条件但可读的入口保留给独立检查。前缀无效的 Tool 仍可报告入口错误或简介警告，同时排除在发现结果外。类型模块决定诊断语义和规则上限。CLI 根据结构化诊断给出本地化建议。Skill 和单行简介警告共用 JSON 编码 `discovery.description`。默认检查离线只读。显式 `--git` 增加本机 Git 核验，包括私有路径隔离。`check list` 展示配置的检查，只有获准调用 `check run NAME` 才执行选中的命令。

引用方维护约束。Task 向 Repo 查询登记键，向 Domain 查询领域目录，在活动和归档卡间追踪父链并检测环路。卡片解析要求任务副本属于引用的仓库。直接读卡只解析指定卡，不追溯父链。清单可以报告非法条目并提示有受保护的省略项，不泄露受保护名称和数量。撤销仓库登记需要完整的活动及归档清单，且无卡片引用或本机映射。无关用户目录不参与引用判断。

## 写入与并发

- **建卡。** `TaskEditor::create` 取得工作区写锁，核实两个任务区的 ID 都可用。`card::initial` 根据语言、已校验的分类和显式字段生成 planned 卡，默认没有执行权限。分类不选择路径或流程。编辑器重新解析卡片、校验引用与排除项，在目标区域私有暂存 TASK.md 和 AGENTS.md。发布前复核目录身份、配置、归档区占用、引用、锁及暂存内容，通过禁止覆盖的重命名发布。失败时只清理自己创建的条目。
- **更新。** 预览与更新共用 `plan`。按原始字节核对可选的预期修订，编辑并限制卡片与卡头大小，重新解析并校验引用。预览返回输入修订，不预留写入权。更新持有 `.wk-write.lock` 和 `.wk-update.lock`，再次核对原文和文件权限后原子替换活动卡。成功返回新修订。冲突或清理结果不确定时先重读再决定是否重试。
- **归档与恢复。** 检查整个源目录，包括受保护路径、链接和 Git 存储。声明任务副本或目标已占用时拒绝移动。整体移动目录，不重写卡片，不跨卷复制。既有指引、附件和修订一起保留。

[files.rs](../crates/kit-core/src/files.rs) 集中处理限量读取、排他创建、暂存与清理。平台代码处理身份、别名、链接或重解析点及重命名语义。锁协调遵守协议的写入方。直接编辑文件可以绕过锁。即使检查通过，接手时仍要核对原卡和授权。

## 扩展与取舍

依据放在 Context 或 Domain，复用流程写入 Skill，独立操作写入 Tool。通过引用显式选择。获得授权后可把任务特有步骤写入该任务的 AGENTS.md。旧工作区无需转换数据。[升级说明](usage.zh-CN.md#旧工作区升级)列出需人工调整的指引和脚本。

新增规则先对齐双语检查规范，再由对应类型实现，查询和写入复用其解析或定位方法。映射诊断和双语建议，更新双语类型规范、示例与用例，覆盖缺失、损坏、有效及受保护的输入。查询保留可用部分，写入无法确认前置条件时拒绝。验证授权另按[开发指南](development.zh-CN.md)处理。

现有文件无法表达独立身份、引用或协作边界时再评估新实体。重复操作确需协调校验或原子写入时再增加管理命令。线性扫描直接反映当前文件，只有测到瓶颈并定义好失效、排除和隐私规则后才考虑索引。类型数量少时保留显式调度。

## 待办存储与恢复

[路由](../crates/kit-core/src/routing.rs)仅在显式查询时沿核验通过的关联查找。按 ID 同步的关系图可补充缺少检出的节点。CLI 向[核心交接操作](../crates/kit-core/src/todo/sync.rs)提供隔离的 [Git 快照](../crates/wk-cli/src/todo/git.rs)。每次推送以前次读到的分支头为父提交，分叉时须重新读取。推送前记录本机待同步意图，丢失回执时用匹配的远端记录确认。转卡复用工作区锁和现有建卡逻辑。重试按来源 ID 找到已创建的卡。即使重启也能从活动或归档卡判断是否等待回写完成。
