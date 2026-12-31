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

todo/<id>.md                        本地待办，一条一个文件
task/<id>/AGENTS.md                 如何接手这项工作
task/<id>/TASK.md                   目标、授权、状态、证据和下一步
task/<id>/versions.json             可选的仓库标识、基线和交接版本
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
| 怎样记录待办、确认谁负责？ | `wk todo`、`wk workspace list --tree` | [本地待办](#本地待办)记录需求，关系树可供判断职责 |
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

待办已改用 `todo/<id>.md`。旧版 `local/todo/` 内的 JSON 文件保留原位，新版不会读取、迁移或删除它们。需要保留的条目可经用户确认后按[待办格式](../crates/kit-core/src/todo/spec.zh-CN.md)整理，沿用原 ID 以保留任务引用。更新旧脚本和指引，移除待办发布、同步步骤和对 `published` 字段的依赖。

独立的 `wk guide` 已删除，旧脚本和 AGENTS.md 中的编写入口改为对应类型命令。本机规则见 `wk workspace` 和 `wk task`。另已删除 `wk task templates` 及所有模板行为。旧 `templates/` 是普通目录。Kit 不自动更改已有卡、指引、附件或目录。获准后再整理需要保留的材料。

额外指引、附件和子目录不再自动生成。团队约定放 Context，专业依据放 Domain，重复步骤写入标准 Skill，独立操作用 Tool 说明。任务局部步骤获准后写入该任务的 AGENTS.md。显式选择所需流程。完整标准包放入 `skills/<name>/`，宿主决定是否加载。已知领域按最长完整前缀关联，未知前缀仍可发现，详见 [Agent Skills](workspace.zh-CN.md#agent-skills)。

## 本地待办

用 `wk todo` 查[待办规范](../crates/kit-core/src/todo/spec.zh-CN.md)。每条待办保存在当前工作区的 `todo/<id>.md`，与 `task/` 平级。文件记录需求、进展和结果，任务卡另记执行授权和证据。是否分享、分享给谁、用什么方式，由用户与 Agent 另行决定。Kit 不替用户设置 `todo/` 的忽略或跟踪规则。

在[应用组](../examples/organization/app-workspace)的临时副本中操作。将 ID 换成新建命令返回的待办 ID。只要求记下问题时，执行第一条即可。

```sh
wk todo new --title "调整客户端字号" --background "大字号时标题截断" --expect "完整显示标题" --repos client
wk todo list
wk todo show ID

# 明确获准建卡后
wk todo promote ID --task title-size
wk task show title-size

# 按实际进展和验收结果更新
wk todo update ID --progress "已修复，等待验收"
wk todo update ID --status done --result "大字号下标题显示完整"
wk todo list --archived
```

- `--target` 只记录负责的工作区 ID，默认当前工作区。指定其他工作区时，文件头另记来源 ID。所有待办命令只操作当前工作区，不向目标投递。
- `promote` 在当前工作区创建带来源 ID 的 planned 任务，授权段留空，待办变为 in_progress。仓库键须在当前工作区有登记。若已建卡但待办未更新，先核对原卡，再用 `wk todo update ID --status in_progress` 补记。
- `update` 可以单独使用。`--progress` 和 `--result` 替换对应说明，传空值可清空。更新或归档任务不改变待办。
- 默认列出 open 和 in_progress。done 和 dismissed 按状态归档，文件留在原处。用 `wk todo list --status done` 精确筛选，改回 open 可重开。仅在明确要求时用 `wk todo remove ID` 删除本地文件，关联任务保留。

### 查看工作区职责

`wk workspace list` 只列直接关联。加 `--tree` 从当前工作区沿已验证的有向 `links` 展开职责与仓库登记，默认三跳，`--max-depth` 可指定 0 到 8。遇到重复副本、深度上限、身份不符或不可用节点时会标注。仓库是叶子节点。

在 `workspace-kit.json` 中可加单行 `description` 说明职责，见[应用组](../examples/organization/app-workspace/workspace-kit.json)。旧版客户端拒绝未知字段。先升级参与协作的客户端，再填写说明。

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

### 跨机器接续

沿用同一个工作区 ID 和任务 ID。纯文本工作只需共享经过审阅的任务卡、接手指引及必要材料。版本记录可选。以下步骤假设活动任务 `export` 已关联登记仓库，且获准核验本机 Git 和写入版本记录。

1. **记录进展。** 把授权边界、决定、待验证项和下一步写回 TASK.md。各仓库的工作由原生 Git 保存，另行确认接手方能获取提交。不要把未提交的改动、仅存在本机的提交或缓存当作已共享成果。
2. **记录版本。** 用 `wk task snapshot export --dry-run --json` 预览，核实输出后用 `wk task snapshot export --if-match REV` 写入。将 REV 换成预览的 `result.revision`。任务目录中可省略 ID。只读本机 Git，不访问远端或更改工作树。每个仓库首次记录的提交作为基线，需要开工基线时在修改前记录一次。后续保留同一登记键和身份的基线。未提交改动（含未跟踪文件及已检出子模块改动）、缺少指定副本、没有提交或身份不符时停止，保留旧文件。
3. **交出。** 先审阅 `git status --short --untracked-files=all`，按授权选择卡片、指引、版本文件、必要父卡和文本材料。核对暂存差异后，用 Git 提交并推送工作区。附件、数据库、原始日志和私人输入放入 `local/`。卡上说明缺失条件或取回方式，不写凭据和本机绝对路径。
4. **接手。** 保护现有修改后通过 Git 获取相应工作区版本。读 `wk task show export --handoff` 和原卡。获准后用 `wk repo status --task export` 比对版本。分支可能前移，以完整提交号为准。缺少副本时按授权用 Git 准备指定版本，再次比对。遇到本机修改或冲突先保留双方工作。
5. **归档和恢复。** 版本记录随目录移动，归档后可用 `wk task show export --archived --handoff` 离线查看。归档或恢复时在同一次提交中核对旧路径移除和新路径加入。Git 不会搬动其他机器的忽略文件。若原目录仍有本机材料，先核对归属并获准安置，再处理同名目录冲突。不要自动清理。

## 仓库和检查

用 `wk repo add api example/api` 登记仓库。需要独立副本时，执行 `wk task update export --repos api --task-copies api` 记录要求，另行准备[指定副本](workspace.zh-CN.md#共享与隔离)。

- `wk repo path api` 只定位。指定独立副本缺失时停止，不回退到共享副本。克隆、工作树、比较、提交和推送直接用 Git。编辑前用 `wk repo status --task export` 核对分支和版本。任务目录内的 list、path、status 默认沿用当前任务。Git 核对 origin 的 owner/repo 后缀，不能据此认证服务器身份。上游差异取自本机引用。
- `wk repo remove api` 只撤销登记。先解除活动卡、归档卡和本机映射中的引用。清单不完整时停止撤销。
- `wk check --git` 增加检出核验。`wk check list` 列出外部检查。审阅命令后，显式运行 `wk check run NAME` 才会在工作区根执行选定命令。

## 共享已有工作区

1. 核对身份和仓库。`wk workspace link notes ../notes` 登记另一个已初始化的工作区，`wk workspace unlink notes` 只解除关联。关联不会导入对方的任务、能力或权限。
2. 现有工作区不会自动调整。需要共享时，先盘点旧任务，参照[忽略规则](../examples/minimal/.gitignore)将整区忽略调整为两区一致的本机隔离。任务仅留本机时忽略 `/task/` 和 `/archive/`。共享时同时提交 `AGENTS.md`、`TASK.md` 和必要父卡，排除私人材料和检出。用 `git check-ignore -v`、`git ls-files` 核实范围。忽略规则不会取消已有跟踪。
3. 按 [JSON v2](client.zh-CN.md) 更新脚本，在干净检出执行 `wk check` 并试做交接。

## 版本与升级

- 初始化或新建任务后，获准联网的 Agent 可单独运行一次 `wk update --check --json` 查询 GitHub Latest。超时 5 秒，不发送工作区数据。有新版时提醒，查询失败不影响原任务。日常命令不检查更新。
- 用 `wk update --check [--json]` 查询。开发构建离线回答。指定工作区根、显式关闭 `--check` 或同时要求查询和跨主版本升级均为用法错误。仅查询支持 JSON。
- 用户明确要求后才运行 `wk update`。程序校验官方压缩包的 SHA-256、内容和版本，仅替换当前程序。跨主版本须先查看发行说明并获同意，再加 `--major`。不允许降级。安装目录只读时手动安装。
- 校验可检测下载损坏，无法识别压缩包与校验清单被同时替换的情况。
