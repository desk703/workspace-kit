# 工作环境与命令

[English](usage.md) · [首页](../README.zh-CN.md)

## 安装 wk

从 [GitHub Releases](https://github.com/desk703/workspace-kit/releases) 下载对应系统和处理器架构的压缩包。核对压缩包的 SHA-256 与 `SHA256SUMS` 中对应的值一致后，再解压。将 `wk` 或 `wk.exe` 放到 Agent 的 PATH 中，在 Agent 使用的终端运行 `wk version` 验证安装。

如果还没有正式版，可用 Go 1.25 或更新版本在源码仓根目录构建。

```sh
go build -o bin/wk ./cmd/wk
export PATH="$PWD/bin:$PATH"
wk version
```

Windows 使用 `go build -o bin/wk.exe ./cmd/wk`，把 `bin` 的完整路径加入 PATH。源码构建显示 `dev`，不参与升级。正式版本从 v1.0.0 开始，工作区和 JSON 格式采用 schemaVersion 2。

## 从哪里开始

运行 `wk`。向上查找最近的 `workspace-kit.json`，在 Git 仓或 worktree 的 .git 边界停止。没有配置时说明如何初始化。`--root DIR` 精确打开指定工作区根，从根视角查询。进入独立工程时要回到外层任务，可显式传根和任务 ID。无需为普通子目录生成说明文件。

- `wk --help` 查看命令。`wk task update --help` 查看更新选项。先写命令和位置参数，再写选项。
- 命令行和新生成的文件默认使用英文。在 Agent 的环境中设置 `WK_LANG=zh` 使用中文，或设置 `WK_LANG=auto` 跟随系统。单次 `--lang en|zh|auto` 优先于 WK_LANG。仅在 auto 模式下依次参考 LC_ALL、LC_MESSAGES、LANG 和系统地区。切换语言不会翻译已有指引和任务卡。
- `--json` 指定 [JSON v2](client.zh-CN.md)。`wk version` 返回程序版本。

## 版本与升级

- `wk update --check --json` 只查询 GitHub Latest 稳定版，最多等待 5 秒，不发送工作区信息。初始化工作区或新建正式任务成功后，若允许联网，Agent 可单独查询一次。有新版就提示当前和目标版本，查询失败不影响原任务。已有 AGENTS.md 由使用者按需补充。普通命令不触发查询。
- 仅在用户明确要求升级后运行 `wk update`。它从官方 GitHub Release 下载当前平台的压缩包，核对 SHA-256、包内文件和程序版本，只替换当前可执行文件，不改工作区。跨主版本先查看发行说明并取得明确同意，再用 `wk update --major`。不会降级。首次安装或目录不可写时请手动安装正式包。
- 校验清单和压缩包来自同一处。SHA-256 可检测下载损坏，无法识别两者同时被替换的情况。

## 工作区

| 命令 | 行为 |
| --- | --- |
| `wk workspace init --name studio` | 建立 AGENTS.md、workspace-kit.json、context/ 和 .gitignore。保留已有指引和 Git 规则，拒绝覆盖已有工作区配置 |
| `wk workspace link notes ../notes` | 登记另一个已经初始化的工作区。相对路径从本工作区根计算 |
| `wk workspace list` | 查看直接关联。不会展开对方的任务或能力 |
| `wk workspace unlink notes` | 仅删除本地关联记录 |

根目录的 `AGENTS.md` 是工作入口。已有指引可补充「先运行 wk，按需用 wk find 找领域、方法和工具」。README.md 可选。初始化为空的 context/ 写入 .gitkeep，随仓库提交即可保留目录。

把团队知识、能力和选定的任务交付物提交到 Git。根目录 `local/` 放本副本的工具数据，内部结构自定，按需创建。任务私有材料放在 `task/<id>/local/`。不同克隆各自独立，共用同一份检出的人也共用其本机目录。已有 `.gitignore` 请核对[示例规则](../examples/minimal/.gitignore)，排除本机映射、运行数据和工作副本。忽略规则不保护已跟踪的文件，也不控制他人的读取权限。

## 发现领域与能力

`wk` 在工作区根目录最多展示六项能力。任务目录优先显示主领域、关联领域，再列公共能力。领域目录只提示该领域和公共能力。运行 `wk find` 查看本工作区全部入口，`wk find research` 按目录名或简介搜索，可用 `--kind domain`、`--kind skill` 或 `--kind tool` 筛选类型。可组合使用，如 `wk find 问卷 --kind skill --json`。

- 技能使用 [skills/&lt;id&gt;/SKILL.md](../examples/team/skills/research-verify/SKILL.md)，工具使用 [tools/&lt;id&gt;/AGENTS.md](../examples/team/tools/common-ratio/AGENTS.md)。领域指引放在 [domains/&lt;id&gt;/AGENTS.md](../examples/team/domains/research/AGENTS.md)。技能私有脚本留在技能目录，公共工具由多个技能按路径引用。
- ID 沿用任务命名规则。`research-verify` 对应已有的 `domains/research/`。多个前缀匹配时取最长领域 ID。`common-` 是公共前缀，无连字符的 ID 也算公共能力。旧目录如 `code-review` 若无对应领域，可改为 `common-code-review` 并同步引用。只有 README.md 的工具需补充 AGENTS.md。
- 只看一级子目录，跳过隐藏和排除项，拒绝链接。命名、领域引用或必需入口无效时，`wk check` 报错，`wk find` 仍列出有效项。
- 领域、技能、工具的入口文件以两行 `---` 包围的文件头开篇，在前 4 KiB 内闭合。`description` 顶格写一行且只出现一次。SKILL.md 保留标准 `name`。Kit 以目录名为 ID，简介最多展示 120 个字符。简介缺失或格式无效时只警告，保留入口路径。工作区根和任务指引无需这个文件头。
- 发现只提供线索。Agent 可以使用宿主已有的技能加载机制，或按返回的工作区相对路径读取所需原文。Kit 不注册技能、不运行工具、不展开其他工作区。执行前核对任务授权和实际指令。

工具入口示例。简介只取自文件头。

```markdown
---
description: 核对问卷比例，标明分母。
---

百分比保留一位小数。
```

## 任务

```sh
wk task templates
wk task templates dev
wk task new export --kind dev
wk task new verify --kind research --parent export
wk task list --parent export --kind research
wk task show verify --handoff --json
wk task update verify --status active --next "核对原始材料" --dry-run
wk task archive verify
wk task list --archived
wk task show verify --archived
wk task restore verify
```

- ID 为 1 到 80 位小写 ASCII 字母、数字、短横线和下划线，以字母或数字开头。正式任务和子任务都需要人的建卡授权。子任务仍在 `task/<id>`，仅在子卡写 Parent。归档和恢复独立于状态，不级联。移动前先妥善处理 repos/ 内的工作副本。归档卡只读，恢复后可更新。
- `new` 和 `update` 接受 `--parent`、`--owner`、`--domain`、`--related research,design`、`--repos api,web`。领域需有对应目录，仓库先登记。更新时用空值解除关联。`list` 可按 `--status`、`--kind`、`--query`、`--domain`、`--parent` 筛选。
- `show` 和 `update` 在任务目录内可省略 ID。`show` 显示原卡，`--handoff` 提供本轮摘要、链接与交接提示。修改前读取 revision，确认后带 `--if-match REV` 执行，以免覆盖别人的新版本。`--dry-run` 仅预览。状态为 planned、active、blocked、review、done。
- 卡头位于首个顶格二级标题或代码围栏之前。标题和字段顶格写。读取、更新预览和写回采用同一边界。注释里的字段不生效，缩进的同名字段请先移到正文或改为顶格。标题、状态和类型必填。字段仅出现一次，支持 Status/当前状态、Kind/类型、Next/下一步、Owner/负责人、Parent/父任务、Domain/主领域、Related/关联领域、Repos/仓库、Task Copies/任务副本。正文直接编辑。`## 本轮工作` 或 `## Current work` 是接续摘要来源。完整卡上限 16 MiB，卡头上限 64 KiB。

## 模板

| 类型 | 默认目录 |
| --- | --- |
| general | 只建 AGENTS.md 和 TASK.md |
| dev | docs、repos、test、local |
| debug | docs、test、local |
| research | docs、output、local |

默认 general。自定义模板见 [article](../examples/team/templates/task/article/TASK.md)。在 `templates/task/<kind>/` 放置含标题和计划中状态的 TASK.md。可选 AGENTS.md 在基础任务指引后追加。其他普通 UTF-8 文件随目录复制，`<task-id>` 在任务卡与附加文件中替换。空目录可写进 directories.txt，每行一条相对路径。模板不执行脚本，拒绝链接、隐藏项、嵌套工作区标记和越界路径。上限 512 项，每个文件 64 KiB，总计 4 MiB。

同名模板覆盖内置目录与卡片。以后修改模板不会重新渲染原任务。推荐目录有明确用途，缺失时不报错。工具创建的任务 local/ 自带忽略规则。脚本、正式回归和交付物在授权范围内回到相应的长期维护位置。

## 仓库和检查

```sh
wk repo add api example/api
wk repo list
wk repo path api
wk task update export --repos api --task-copies api
wk repo status --task export
wk check list
wk check
wk check --git
```

`wk repo remove api` 只撤销登记。先解除活动任务、归档任务、自定义模板卡头和本机映射里的引用。无法完整核对时保留登记。正文提到仓库名不影响撤销。

默认 `repos/api`，本机覆盖示例为 `workspace-kit.local.json` 中的 `{"repositories":{"api":"../local-api"}}`。独立副本放在 `task/<id>/repos/api`。命令始终是 `wk repo`。

| 卡片与目录 | 定位结果 |
| --- | --- |
| `--repos api`，任务下无副本 | 共享检出，可用本机映射 |
| 同时指定 `--task-copies api` | 只选该任务的 api 副本。缺失时报告不可用 |
| 发现未声明的独立副本或旧的单数目录 | 停止选择，核对目录和卡片 |

新建和更新均支持两项参数。任务副本名称必须属于关联仓库。上述示例只登记需求，副本由使用者准备。准备前 `wk check --git` 会失败。任务目录内的 list、path、status 默认沿用当前任务，也可用 `--task ID` 指定。`path` 只定位，无法安全选择时失败。动手前用 status 核对实际分支与版本。

归档和恢复前，先按工程约定妥善迁出工作副本，再用 `wk task update export --task-copies ""` 解除要求。移动只针对原卡所在目录。Kit 在移动前检查整个目录，包括隐藏位置。发现 Git 标记、嵌套工作区、符号链接、未处理的副本或无法检查的内容就停止。不会清理工作树。

`repo status` 读取本地 Git 仓根、origin 的 owner/repo 后缀、分支、提交与工作树。上游差异仅反映本机引用。该核对不验证服务器身份。`wk check` 验证结构、关系和模板。卡片中指向 docs、test、output、local 的简单文件链接若缺失会给出警告，不阻断检查。`--git` 额外调用本机 Git 核对已登记仓库与活动任务引用的副本，未检出也会失败。`wk check run NAME` 运行配置中显式选择且已审阅的命令数组，工作目录为根。不会自动运行外部检查。

接管或调整工作区结构时，先运行 `wk check --json`。根据问题代码、路径和建议，在授权范围内修复，再运行相同检查。仅有警告时退出码为 0。Kit 不自动修复。

工作区位于 Git 工作树内时，`wk check --git --json` 还会核对[本机路径](../examples/minimal/.gitignore)的索引和实际忽略规则，覆盖活动和归档任务。忽略规则缺失会警告，已跟踪的本机数据即使后来被忽略仍报错。私下核对索引，取消跟踪或删除前需取得授权。检查使用路径探测，不写入文件。全局忽略规则因人而异，共享规则还需在新克隆中验证。

## 工作区身份与可见范围

初始化自动生成稳定的 id，也可指定 `wk workspace init --id studio`。显示名称可以修改。共享配置只记录相对位置。关联只读取目标的共享标记并核对 id，不展开任务、继承授权或执行检查。各机器可在 `workspace-kit.local.json` 用 `{"links":{"notes":"../my-notes"},"exclude":["restricted"]}` 补充本机路径和排除规则。身份不符或目标缺失时 `wk check` 失败。

```json
{"schemaVersion":2,"id":"studio","name":"Studio","links":{"notes":{"id":"notes","path":"../notes"}},"exclude":["tmp*","private"]}
```

`exclude` 对任意深度的每个文件名或目录名按 Go `path.Match` 匹配，区分大小写，模式中不写路径分隔符。两份配置取并集。定位根和读取配置是启动前提。Kit 在进入后续目录或读文件前检查排除规则，直接请求会拒绝，枚举会跳过。模板中有受保护内容时拒绝整份复制。排除规则约束 Kit 自身，宿主、Git 和外部命令的访问由各自权限控制。

任务启动和交接读取「目标」「范围与授权」「本轮工作」三个二级标题。缺失或不可靠的授权会显示尚未确认。执行前核对原卡。`wk task list` 可带警告返回部分清单，`wk check` 对损坏卡片仍失败。依赖完整清单的撤销登记操作会停止。`wk check list` 只显示名称和用途。

## 模板引用怎样验收

| 引用位置 | 校验时机与结果 |
| --- | --- |
| 模板卡头的 Parent、Domain、Related、Repos、Task Copies | 预览、检查和建卡时核对。父任务和领域需存在，仓库先登记，独立副本是关联仓库的子集。无需提前检出 |
| 模板实际创建的文件与目录 | 预览时核对目录和文件。非法路径、符号链接、隐藏或受保护的材料会阻止创建 |
| 正文链接 | 可以先写 `[报告](docs/report.md)`，以后再生成报告。建卡后 `wk check` 对 docs、test、output、local 中简单链接指向的缺失材料只给提示 |

链接提示只覆盖简单写法，跳过含反引号的行、缩进示例、围栏、引用和注释。Kit 不递归读取链接目标。专业项目若必须先有输入文件，可通过 `wk check run` 显式运行专项检查。

## 不确定时怎样处理

- 归档与恢复按同一目录下的 Git 管理结构组合判断。裸仓库、独立 Git 管理目录和工作树登记即使没有 .git 后缀也可能阻止移动。先核对依赖它的工作树，按工程流程妥善迁出，复核 `git worktree list` 与各副本的 `git status` 后再尝试。不要直接搬动管理文件。Kit 不自动清理或修复登记。
- 摘要只忽略可确定的整行单条 HTML 注释。授权与注释混排、跨行注释、缩进示例、代码围栏、引用块、重复或超长授权段都可能使授权显示尚未确认。用 `wk task show` 核对原卡，不能从下一步推断授权。查询、讨论和审阅默认只读。

## 迁移与回退

1. 保留旧程序、原目录及未跟踪和忽略的材料。在新目录执行 `wk workspace init`，重新登记仓库和关联，单独配置本机路径。wk 不会自动转换旧工作区。
2. 模板放在 `templates/task/<kind>/`。任务使用工作区内唯一的平铺 ID，父子关系写入 Parent。逐卡核对状态、授权、引用、证据和实际副本。通过 Git 安排工作树，勿手搬管理文件。
3. 任务仅留本机时忽略 `/task/` 和 `/archive/`。共享任务时同时提交 AGENTS.md、TASK.md 和必要的父卡，排除私人材料和检出。用 `git check-ignore -v`、`git ls-files` 核实范围。忽略规则不会取消已有跟踪。
4. 按 [JSON v2](client.zh-CN.md) 更新脚本，在干净检出执行 `wk check` 并试做交接。回退时暂停写入，核对并转移新增工作，再同时切回原程序与目录。
