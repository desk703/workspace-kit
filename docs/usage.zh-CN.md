# 使用指南

[English](usage.md) · [首页](../README.zh-CN.md) · [工作区规范](workspace.zh-CN.md) · [JSON v2](client.zh-CN.md)

用 `wk help` 或 `wk --help` 看总览，用 `wk <类型>` 看规范。`wk task --help` 列出任务操作，`wk task update --help` 只展示更新语法、参数与写入保护。帮助可在工作区外离线查看。参见[设计决策](design.zh-CN.md)。

## 安装 wk

从 [GitHub Releases](https://github.com/desk703/workspace-kit/releases) 下载匹配平台和架构的压缩包，对照 `SHA256SUMS` 核对后解压。将 `wk` 或 `wk.exe` 所在目录加入 Agent 的 PATH，在其终端运行 `wk version` 验证。

也可在源码根目录使用 Rust 1.89 或更高版本运行 `cargo build --release --locked -p wk-cli`。程序位于 `target/release/wk`，Windows 下为 `wk.exe`。将程序所在目录的完整路径加入 PATH。源码构建显示 dev，不参与升级。程序版本与 JSON 格式版本相互独立。

## 建立或接管工作区

在已有空目录中初始化中文工作区，用 `wk workspace init --name Studio --lang zh`。可加 `--id studio` 指定稳定 ID。已有指引和 Git 忽略规则会保留，已有共享配置会阻止重复初始化。空的 `context/` 会生成 `.gitkeep`，随仓库提交即可保留目录。

已有工作区先读根 `AGENTS.md` 并运行 `wk`。程序向上查找最近的 `workspace-kit.json`，遇到 Git 仓或工作树边界就停。从嵌套仓库访问外层任务时，用 `--root DIR` 指定工作区根并明确给出任务 ID。接管时运行 `wk check --json`，按授权修复后复查。诊断见[工作区规范](workspace.zh-CN.md)。

用 `wk --help` 查命令，位置参数写在选项前。界面默认英文，`WK_LANG=zh` 切到中文。仅 `auto` 模式依次参考 LC_ALL、LC_MESSAGES、LANG 和系统地区。单次 `--lang en|zh|auto` 优先于 WK_LANG，已有文件保持原文。

## 目录与作用范围

[最小工作区](../examples/minimal)只需要前三项。其余按需建立，入口随对象一起创建。每行相对于同一个工作区根目录。

```text
workspace-kit.json                  身份和共享登记
AGENTS.md                           全局工作约定
context/                            跨领域知识，可加 AGENTS.md 导航

domains/<id>/AGENTS.md              专业规则、依据及原始资料入口
skills/<id>/SKILL.md                可复用的工作方法，可随附脚本和资料
tools/<id>/AGENTS.md                独立操作的用法、依赖和风险

task/<id>/AGENTS.md                 如何接手这项工作
task/<id>/TASK.md                   目标、授权、状态、证据和下一步
archive/<id>/                       归档后的任务目录，恢复后才能更新

repos/<name>/                       默认工作副本
task/<id>/repos/<name>/             任务指定的独立副本
workspace-kit.local.json            本机路径映射和排除项
local/                              当前工作区的本机数据
task/<id>/local/                    仅本任务使用的本机材料
```

- **工作区边界。** 最小[共享标记](../examples/minimal/workspace-kit.json)只有 `schemaVersion`、`id`、`name`。无需另建 `config/`。可选登记仓库、关联工作区、检查和排除项。本机映射只覆盖已有登记。
- **领域关系。** `domains/`、`skills/`、`tools/` 在根目录下平级。任务卡用主领域和关联领域选择判断依据。v2 按名称前缀将 `research-verify` 关联到 `research`，`common-ratio` 为公共工具。方法与工具之间通过正文引用。新增前核对[命名规则](workspace.zh-CN.md#领域与能力)。
- **任务材料。** `task/<id>/` 下按需用 `docs/` 放方案，`test/` 放专项验证，`output/` 放交付物。父子任务在目录中平铺，子卡声明父任务。标记“已完成”不会自动归档。
- **自有目录。** 可以保留 `Product/`、`scripts/` 等业务目录，通过工作区或领域指引引用。普通文件不会自动进入 `wk find`。

## 编写根 AGENTS.md

以下示例可按团队需要改写。它只使用当前命令。初始化生成的[完整默认指引](../crates/kit-core/src/workspace/workspace.zh-CN.txt)另含本机隔离与升级提示。

```markdown
# 工作入口

先运行 wk 定位。Context 放共同约定，Domain 提供判断依据，
Skill 说明做法，Tool 提供独立操作，Task 记录本次交付与进度。

在任务内先读 TASK.md 原卡，核对目标、范围与授权、进展和下一步。
没有当前任务时，仅在需要找工作时运行 wk task list，不默认接手。
用 wk find 按需找入口，沿领域指引读取相关方法、工具说明和原始证据。

咨询、讨论和审阅保持只读。建卡或建子任务须明确授权。运行外部工具或扩大范围前须明确授权。
创建或调整工作区对象前用 wk <类型> 查规范。接管或变更结构前后用 wk check --json。
获准推进后，将决定、证据和下一步写回原卡。本机配置、私有材料和检出不提交。
```

根指引写稳定规则，任务指引写局部步骤，任务事实只在原卡维护。宿主决定是否自动加载指引或 Skill。`wk` 能列出路径和摘要，执行权限由人和宿主控制。结构检查通过也要核对授权。

## 如何选择命令

| 要回答的问题 | 当前可用的命令 | 范围 |
| --- | --- | --- |
| 我在哪里？ | `wk` | 按当前位置给出适用指引和任务摘要。任务内按主领域、关联领域、公共能力预览，最多六项 |
| 有哪些领域、技能和工具？ | `wk find`、`wk find 问卷`、`wk find --kind tool --json` | 当前工作区内可见的 `domain`、`skill`、`tool`，按 ID 或简介匹配，范围可超出当前任务 |
| 哪些任务涉及研究？ | `wk task list --domain research` | 主领域或关联领域。`--query` 查 ID 或标题，用 `--archived` 查归档区 |
| 上次允许做到哪一步？ | `wk task show first-review` | 读取原卡。`--handoff` 返回交接摘要，嵌套的进展细节要回原卡核实 |
| 有哪些仓库、工作区和外部检查？ | `wk repo list`、`wk workspace list`、`wk check list` | 分别查询登记、直接关联和检查说明 |
| 如何编写入口，结构是否合规？ | `wk tool --lang zh`、`wk check --json` | 前者提供规范，后者离线检查当前工作区 |

在[编辑工作室](../examples/team)中，`wk find 分母` 能找到核验技能和比例工具。`wk find 回收数` 找不到只出现在技能正文中的词。空结果时换用 ID 或简介中的词，也可按类型查找，加 `--json` 核对 `incomplete` 和 `warnings`。要找知识正文，沿指引打开文件或使用本地文本搜索。

## 类型规范

不带子命令即可离线阅读，支持 `--lang zh` 和 `--json`，工作区外也可用，不扫描实例。下列链接是程序内嵌的权威编写说明。检查判据以[检查规范](workspace.zh-CN.md)为准。

[`wk workspace`](../crates/kit-core/src/workspace/spec.zh-CN.md) · [`wk context`](../crates/kit-core/src/context/spec.zh-CN.md) · [`wk domain`](../crates/kit-core/src/domain/spec.zh-CN.md) · [`wk skill`](../crates/kit-core/src/skill/spec.zh-CN.md) · [`wk tool`](../crates/kit-core/src/tool/spec.zh-CN.md) · [`wk task`](../crates/kit-core/src/task/spec.zh-CN.md) · [`wk repo`](../crates/kit-core/src/repo/spec.zh-CN.md) · [`wk todo`](../crates/kit-core/src/todo/spec.zh-CN.md)

接入已有工具时，先用 `wk find --kind tool` 查重。阅读工具指引，获准后编写入口，再用 `wk check --json` 和 `wk find` 验证。登记用法、安装程序和实际执行分别核对授权。

## 旧工作区升级

两项破坏性变更。独立的 `wk guide` 已删除，旧脚本和 AGENTS.md 中的编写入口改为对应类型命令。本机规则见 `wk workspace` 和 `wk task`。另已删除 `wk task templates` 及所有模板行为。旧 `templates/` 是普通目录。Kit 不自动更改已有卡、指引、附件或目录。获准后再整理需要保留的材料。

额外指引、附件和子目录不再自动生成。团队约定放 Context，专业依据放 Domain，重复步骤写入标准 Skill，独立操作用 Tool 说明。任务局部步骤获准后写入该任务的 AGENTS.md。显式选择所需流程。完整标准包放入 `skills/<name>/`，宿主决定是否加载。已知领域按最长完整前缀关联，未知前缀仍可发现，详见 [Agent Skills](workspace.zh-CN.md#agent-skills)。

## 任务

获准后，`wk task new order-refund --kind prd` 仅创建计划中的 TASK.md 和接手指引 AGENTS.md，未授予执行权限。分类省略时为 general，合法自定义值无需登记。用 `wk task list --kind prd` 筛选。与 `wk find --kind skill` 的入口类型筛选相互独立。

以下示例会创建任务和子任务，需要明确授权。最后一条命令只预览更新。

```sh
wk task new export --kind dev
wk task new verify --kind research --parent export
wk task list --parent export --kind research
wk task show verify --handoff --json
wk task update verify --status active --next "核对原始材料" --dry-run
```

任务目录内 show 和 update 可省略 ID。用 `wk task show` 看原卡，核对授权。正式更新时用 `--if-match REV` 提交上次读取的 revision，防止覆盖新版本。传空值可解除引用。参数见 `wk task update --help`，文件格式见[任务](workspace.zh-CN.md#任务)。

可以做一次交接练习。让第一个会话在 export 原卡写明“导出订单 CSV，仅做规划，下一步确认列名”。在 `task/export/` 打开新会话，只要求它运行 `wk` 并读原卡。接手者应知道列名未定、还不能写代码。

用 `wk task archive verify` 归档，`wk task list --archived` 查找，`wk task restore verify` 恢复。移动前通过 Git 妥善迁出工作副本，再用 `--task-copies ""` 清除要求。Kit 也检查隐藏路径。嵌套工作区、链接、Git 管理信息（含裸仓库和独立管理目录）或无法核对的内容可阻止移动。先查 `git worktree list` 和 `git status` 再重试。

## 仓库和检查

用 `wk repo add api example/api` 登记仓库。需要独立副本时，执行 `wk task update export --repos api --task-copies api` 记录要求，另行准备[指定副本](workspace.zh-CN.md#共享与隔离)。

- `wk repo path api` 只定位。指定独立副本缺失时停止，不回退到共享副本。克隆、工作树、比较、提交和推送直接用 Git。编辑前用 `wk repo status --task export` 核对分支和版本。任务目录内的 list、path、status 默认沿用当前任务。Git 核对 origin 的 owner/repo 后缀，不能据此认证服务器身份。上游差异取自本机引用。
- `wk repo remove api` 只撤销登记。先解除活动卡、归档卡和本机映射中的引用。清单不完整时停止撤销。
- `wk check --git` 增加检出核验。`wk check list` 列出外部检查。审阅命令后，显式运行 `wk check run NAME` 才会在工作区根执行选定命令。

## 共享已有工作区

1. 核对身份和仓库。`wk workspace link notes ../notes` 登记另一个已初始化的工作区，`wk workspace unlink notes` 只解除关联。关联不会导入对方的任务、能力或权限。
2. 任务仅留本机时忽略 `/task/` 和 `/archive/`。共享时同时提交 `AGENTS.md`、`TASK.md` 和必要父卡，排除私人材料和检出。用 `git check-ignore -v`、`git ls-files` 核实范围。忽略规则不会取消已有跟踪。
3. 按 [JSON v2](client.zh-CN.md) 更新脚本，在干净检出执行 `wk check` 并试做交接。

## 版本与升级

- 初始化或新建任务后，获准联网的 Agent 可单独运行一次 `wk update --check --json` 查询 GitHub Latest。超时 5 秒，不发送工作区数据。有新版时提醒，查询失败不影响原任务。日常命令不检查更新。
- 用 `wk update --check [--json]` 查询。开发构建离线回答。指定工作区根、显式关闭 `--check` 或同时要求查询和跨主版本升级均为用法错误。仅查询支持 JSON。
- 用户明确要求后才运行 `wk update`。程序校验官方压缩包的 SHA-256、内容和版本，仅替换当前程序。跨主版本须先查看发行说明并获同意，再加 `--major`。不允许降级。安装目录只读时手动安装。
- 校验可检测下载损坏，无法识别压缩包与校验清单被同时替换的情况。

## 跨工作区待办

先用 `wk todo` 读[待办规范](../crates/kit-core/src/todo/spec.zh-CN.md)。Todo 保存要解决的问题和预期结果。发布、认领、授权建卡和执行是独立决定。新建草稿、查看清单、预览和查找归属均可离线完成。

### 找到负责的工作区

在工作区根可选建 `workspace-routing.json`。例子见[应用组](../examples/organization/app-workspace/workspace-routing.json)。`owns` 明确声明负责的仓库，`topics` 写用户会说的关键词。登记一个仓库只表示可以引用它。

```sh
wk workspace route "调整客户端字号" --repo orchard/client --json
wk workspace route "排版" --max-depth 2
```

从当前工作区沿已核验的有向关联查找，默认三跳，最多八跳。遇到环会去重。按明确负责的仓库、关键词、仓库登记、领域、工作区 ID 和职责简介匹配。路径长度只辅助排序。检查 `via`、`reasons` 与 `warnings`，同分、无匹配、重复副本或查询不完整时不会推荐。命令不写入，也不自动选中目标。原来的 `wk workspace list` 仍只列直接关联。

### 从发现到回写

在两台机器上将环境变量 `WK_TODO_STORE` 设为同一受信任的私有 Git 仓库，例如 `https://github.com/ORG/private-inbox.git`。也可用本机裸仓库的绝对路径。授权由本机 Git 管理，不在 URL 里放凭据。仓库可以为空。首次发布会建立独立分支 `wk-todos`。只向该分支写共享记录，现有代码分支及工作树不参与。共享仓库内所有有读取权限的人都能读取全部历史，各工作区的目录不构成权限隔离。不同信任范围用不同仓库。

以下示例使用[果园工作室](../examples/organization/README.md)的私有副本。每次调用请将 ID、REV、CLAIM_REV 和 TASK_REV 换成相应输出中的值。每一步需有对应授权。

```sh
# 协调方在 company-root 发现问题。省略 --target 时归当前工作区
wk todo new --target orchard-app --title "调整客户端字号" --expect "大字号下完整显示标题" --repos client --json
wk todo publish ID --dry-run --json
wk todo publish ID --if-match REV

# 接手方在 app-workspace 读取并认领。先核对需求和本工作区指引
wk todo sync --pull
wk todo list --status open
wk todo show ID --json
wk todo claim ID --owner editor --if-match REV --json
wk todo promote ID --task title-size --if-match CLAIM_REV
wk task show title-size

# 获准执行并完成验收后，将详细证据写在原卡。只共享审阅过的结果
wk task update title-size --status done --dry-run --json
wk task update title-size --status done --if-match TASK_REV
wk todo sync --push ID --result "大字号验收通过" --evidence "review-12"

# 协调方回到 company-root
wk todo sync --pull
wk todo show ID
```

- `new` 在 `local/todo/` 下写本机草稿。用目标工作区的仓库登记键。发布只发送预览中的 Markdown。共享文件位于 `<目标工作区 ID>/todo/<待办 ID>.md`。工作区名称、来源路径、任务卡和附件不会自动上传。
- `claim` 在共享端竞争认领。只有获胜的本机副本能转卡或在建卡前 `wk todo release ID --if-match REV`。不再处理的开放待办用 `wk todo dismiss ID --reason TEXT --if-match REV`。负责人是显示名称，不能代替访问控制。
- `promote` 创建 `planned` 任务，目标段载入待核实的需求，授权段留空。先核对用户指令和原卡。转卡中断时检查两端并用同一任务 ID 恢复。禁止复制 `local/` 到其他副本。临时云端副本销毁前先完成回写或安排交接。
- `task update` 不联网。完成后本机待办显示 `pending`。仅 `sync --push ID` 复核活动或归档卡并回写完成，结果与证据都是可选单行文字。命令失败或回执丢失时先用 `sync --pull`、`show ID` 核对。仍有未送达结果时可重试 `sync --push ID`。期间原卡发生变化时，先复核再重新提供审阅过的 `--result` 或 `--evidence`。遇到冲突应检查共享记录、本机意图与任务绑定，不强推。

### 没有目标检出时

管理员可在共享分支根维护可选 `routes.json`，只列允许发现的有向关系和职责。以下例子允许文案组经协调方找到应用组。记录不提供文件系统路径或凭据。

```json
{"workspaces":[{"workspaceId":"orchard"},{"workspaceId":"orchard-app","owns":["orchard/client"]}],"links":{"orchard-content":["orchard"],"orchard":["orchard-app"]}}
```

`wk todo sync --pull` 同时刷新该目录的本机快照。随后 `wk workspace route` 可离线读取与当前存储匹配的快照，返回没有本机根的候选。检查同步时间和收件目标。向快照中的目标首次发布时会复核共享目录。目录已变化时，草稿留在本机，请拉取后重新核对归属。已知目标 ID 也可直接投递，无需配置目录或检出对端。真正转卡仍在目标工作区内完成。
