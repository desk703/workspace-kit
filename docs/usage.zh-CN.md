# 配置与命令

[English](usage.md) · **简体中文** · [返回首页](../README.zh-CN.md)

显式 `--root DIR` 只使用指定目录。否则从当前位置向上查找最近的 `workspace-kit.json`，到 Git 仓库或 worktree 的 `.git` 边界为止。未匹配时沿用当前目录，坏配置直接报错。`init` 只初始化显式目录或当前目录。进入嵌套业务仓后，操作外部工作区请同时传目录和任务 ID。启动、配置、任务和 Skill 查询不会执行已声明的检查。

| 命令 | 行为 |
| --- | --- |
| `wk version` | 显示 CLI 版本 |
| `wk prime` | 定位当前工作对象，统计主任务，最多展示五张未完成且状态明确的卡 |
| `wk task list` | 所有主任务摘要，含已完成和状态不明的卡 |
| `wk inspect` | 查看合并后的工作流入口、Skill 路径、已声明仓库及检查 |
| `wk init` | 在已有目录创建最小配置，已有文件时停止 |
| `wk task new first-review` | 创建新的任务目录和计划中任务卡，遇到同名目录停止 |
| `wk check run tools` | 在工作区根运行一个已声明的外部检查 |

除 `check run` 外，均可在命令末尾加 `--json`。新建任务的每段 ID 由小写英文字母、数字、连字符、下划线组成，首位为字母或数字，最多 80 个字符。避开操作系统保留名称。

## 界面语言

按以下顺序选择帮助、摘要、工作流、交接清单和报错的语言。

1. 单次命令用 `--lang en` 或 `--lang zh`。可以放在命令前，如 `wk --lang zh workflow task`，也可以放在命令和任务 ID 后，如 `wk task prime first-review --lang en`。
2. 终端偏好用 `WK_LANG`。在 Bash 或 Zsh 中运行 `export WK_LANG=en`，在 PowerShell 中运行 `$env:WK_LANG = 'en'`。将值换成 `zh` 即可固定使用简体中文。
3. 默认的 `auto` 依次读取 `LC_ALL`、`LC_MESSAGES`、`LANG` 中第一个非空值。三项都未设置时，macOS 读取首选语言，Windows 读取用户界面语言。`zh` 及其地区、文字变体使用简体中文。其他情况（包括 `C` 和 `POSIX`）使用英文。

`wk prime --lang auto` 可临时忽略终端偏好。要恢复自动选择，运行 `unset WK_LANG` 或在 PowerShell 中运行 `Remove-Item Env:WK_LANG`。无法识别的 `WK_LANG` 回退到英文。无效的 `--lang` 会在执行前返回退出码 2。

界面语言只影响内置提示。命令、选项和状态参数始终用英文，例如 `--status review`。任务原文、项目模板、外部检查输出和 [JSON v1](client.zh-CN.md) 不随界面语言改变。新建任务和 Skill 的内置模板使用英文。

## 任务定位和子任务

```text
task/
  survey/
    TASK.md
    local/
    subtask/
      sources/
        TASK.md
        local/
      outline/
        TASK.md
        local/
```

一张卡对应一个 Task，目录决定父子关系。配置了 `tasksDir` 时用它替换上图的 `task`。主任务 ID 是 `survey`，子任务完整 ID 是 `survey/sources`。输入完整 ID 即可从任意目录指向同一张卡。单段 ID 始终指主任务。不同父任务下可以重用子任务名。以下命令可在空目录试用。

```sh
wk init
wk task new survey
wk task new survey/sources --kind research
wk task new survey/outline
wk task list --parent survey
wk task list --parent survey --kind research
wk task prime survey/sources --json
wk task update survey/sources --status active --owner "资料编辑" --next "核对原稿" --add-fields --dry-run
```

确认预览后去掉 `--dry-run` 并带上 `--if-match REV`。进入 `task/survey/subtask/sources/local` 后，执行 `wk prime` 检查当前对象，再用 `wk task prime --handoff` 交接。父任务可通过 `wk task prime survey` 单独读取。每张卡独立维护状态、负责人、下一步和正文中的验收结论。父子关系不改变授权、写入范围或其他卡的状态。

- `wk prime` 保留工作区摘要，另列当前对象、任务卡、版本、父卡、资料目录以及从根到当前目录的普通 `AGENTS.md` 文件。配置、工作流、指南和 Skill 选择表只给入口。用 `wk task prime ID` 查看到目标卡目录的规则入口、当前段落和已有 `NEXT.md`。其他材料可在本轮工作中用 Markdown 链接指明，工具不自动加载。
- 根目录和任务目录外没有当前任务。遇到 `subtask/` 容器、缺卡、排除的目录、第二层子任务或资料目录中意外的 `TASK.md`，定位失败并给出原因。此时省略 ID 的读写会失败，不会回退到上一级。需要操作已知任务时核对根目录并指定完整 ID。
- 保持原有工作区发现规则。没有配置时可以在根目录直接操作，或同时传入 `--root` 和完整 ID。需要跨目录自动定位时在工作区根执行一次 `wk init`。显式 `wk prime --root DIR` 只查看该根。嵌套 Git 仓内可用 `wk task prime survey/sources --root DIR` 选择外层任务。
- `task list --parent ID` 仅扫描指定主任务的直属子卡。父卡必须是普通文件，暂无子任务时返回空列表。父、子目录名分别应用排除规则。子任务沿用工作区模板，模板中的 ID 替换为完整 ID。没有额外的登记文件。

## 恢复与交接

- `wk workflow [task|skill|review]` 读取工具内置方法和当前仓入口。`wk inspect` 标明版本、根目录、配置文件、指南及选择表。
- `wk task list --query 关键词 --status review` 对 ID 和标题摘要做不区分大小写的子串匹配，筛选条件可单独使用。计数仍覆盖本次列表范围内的全部卡片。
- `wk task new ID` 同时创建 `local/`。`wk task show ID` 输出 UTF-8 原文。`wk task prime ID` 输出路径、版本摘要、卡头和唯一的 `## 本轮工作` 或 `## Current work` 段，各段最多 1600 字符。列出至多 12 个章节标题、12 个显式任务链接和已有 NEXT.md 入口，不自动读取链接目标或历史正文作为当前决定。单卡显式读取上限 16 MiB。
- `wk task prime ID --handoff` 在同一摘要后附交接核对项。标出当前输入和排除的候选、复现条件、证据、未验范围与接收决定，避免推断授权。跨机器使用时另给可访问的取件引用。
- 当前目录位于已配置仓的任务目录内时，show、prime 和 update 可以省略 ID。不会根据时间、分支或其他会话自动选择。
- `wk task update ID --status active --next "复验" --if-match REV` 用读取结果的 revision 保护编辑。状态和下一步可单独更新，`--next ""` 清空下一步。状态仅接受五个内置英文值。保留原卡正文和格式，复合说明、重复或冲突字段需先人工核对。旧卡缺字段时用 `--dry-run` 只读预览，再用 `--add-fields` 明确添加所给字段。JSON 预览的 revision 对应原文件。
- 任务写入用同目录独占 `.wk-update.lock` 暂存、复查后替换。若写入进程被强制终止，先确认无人写入并核对残留文件。外部编辑器不共享此锁，写入前请重读。保留旧版可读的任务标题和状态格式。

## 本地 Skill

`wk skill list` 列出名称、描述和路径，提示已有 AGENTS.md 或 SKILLS.md。`wk skill show NAME` 显示原文。用 `wk skill new NAME` 在本仓创建骨架，名称为至多 64 个小写字母、数字和单连字符，首尾不带连字符。填好描述再用 `wk skill check` 检查。只检查含 SKILL.md 的直属目录，跳过纯资源目录。检查 front matter 的 name 与 description，支持简单标量和常用缩进多行文本，不提供完整 YAML 校验。Skill 选择和宿主启用仍由项目与 Agent 决定。

## 直属仓库

`wk repo list` 和 `wk repo path NAME` 只解析声明和路径，不保证检出有效。本机 `local_repo_map.json` 若存在，按已声明短名覆盖默认路径，允许本机绝对路径及相对工作区根的路径。先检查本机映射，避免指向不受信任的目录。工具不读取其他工作区的清单。

`wk repo status [NAME]` 对选中的本地 Git 检出核对仓根与清单的 owner/repo 后缀，报告实际分支、提交、修改和已知上游差异。缺失、身份不符或命令失败时显示「不可用」（JSON 为 `unavailable`）。仅读取本地引用，不抓取远端，不同步工作树，不检查嵌套子模块。应对照任务卡里的实际工作副本与版本另行核对。

## 任务卡

每个任务使用独立的目录。把下面的内容保存为 `task/first-review/TASK.md` 即可被发现。

```markdown
# 确认首批交付范围

- 当前状态：进行中
- 下一步：编辑核对清单，确认缺少的输入

## 本轮工作

本轮以签收稿 A 为准。交付后记录接收人、采用范围、复测项和证据入口。
```

摘要位于文件开头，支持 UTF-8、BOM 和 CRLF。只取二级及更深标题或代码围栏前的内容。建议把目标、历史和证据放在二级标题下。标题和下一步在摘要中各最多展示 100 个字符。正文保留原样。摘要区应小于 64 KiB。

- 可选的 `- Kind: research` 和 `- Owner: 编辑`（或 `- 负责人：编辑`）使用单行文本，也支持双列表格。取去掉首尾空白的原值。空字段或重复字段不输出该项，更新其他字段时保留其原文。Kind 无内置枚举、默认值或流程含义。
- `task new ID --kind 值` 可设置或覆盖模板类型，`task list --kind 值` 按大小写精确匹配，可与其他筛选组合。`task update ID --kind 值 --owner 名称` 可单独或同时修改，传空字符串清空。缺字段和条件更新规则同下一步，重复字段需人工消歧。
- 状态字段支持 `- Status: active`、`- 当前状态：进行中` 或 Markdown 双列表格 `| 当前状态 | 进行中 |`。下一步对应 `Next` 或 `下一步`。
- 只保留一个当前状态，值独占字段。缺失、重复或未映射的值计为 `unknown`，不依据文件时间、提交、归档或任意正文判断进度。
- 同一状态按任务目录名排序。读取直属非隐藏任务目录内的普通 `TASK.md` 文件，跳过链接卡片、链接任务目录和嵌套的过程文件。默认目录不存在时返回空列表。显式指定的任务目录不存在时另附警告。单卡读取或编码错误会报告路径并计入 `unknown`，其他卡照常返回。整个目录无法读取时命令失败。
- 旧卡支持「状态」、加粗字段名、全角空格和句号分隔。状态值以完整一句「已完成。」开头且没有冲突状态时可识别为完成。「已完成初步验证」和「已合并」仍需核对。只在续做或复查时更新原卡即可。

| JSON 状态与排序 | 内置中文值 |
| --- | --- |
| active | 进行中 |
| blocked | 受阻 |
| review | 待评审 |
| planned | 计划中 |
| done | 已完成 |
| unknown | 需核对原卡，不能用作别名目标 |

## 配置与业务定制

`workspace-kit.json` 独立于项目原有的 `workspace.json`。没有配置也可读取默认布局。配置和工作流文件各自使用 `schemaVersion: 1`，大小上限 64 KiB。未知字段、未知版本、缺失的工作流或指南会产生错误。

```json
{
  "schemaVersion": 1,
  "name": "Example Studio",
  "workflow": "workflow/team.json",
  "tasksDir": "work",
  "skillsDir": "skills",
  "repositories": {"editor": "repos/editor"},
  "statusAliases": {"等确认": "review"}
}
```

配置按下列顺序生效。

1. 工具默认值为根目录名、`task` 和 `skills`。
2. 可选的 `workflow` 指向一份本地共享配置，参见 [team.json](../examples/team/workflow/team.json)。允许下表字段以及 `schemaVersion`。仅加载一层，不递归导入。
3. 工作区配置的非空路径覆盖共享值。别名、检查和仓库映射按键合并，同名检查整体替换。两层的排除规则共同生效。`name` 和 `workflow` 仅可在工作区配置声明。

| 字段 | 含义 |
| --- | --- |
| tasksDir | 任务父目录 |
| taskTemplate | 新任务使用的 Markdown 模板，省略时使用内置格式 |
| repositoryManifest | 从现有 JSON 清单提取直属仓库，由 `repositories` 按短名覆盖 |
| exclude | 任务和 Skill 父目录下要跳过的直属目录名模式，例如 `["tmp*"]`。禁止创建匹配的任务。按大小写匹配单个名称，不支持带目录分隔符的路径 |
| skillsDir | 查找直接子目录中的 SKILL.md，只展示入口，不加载正文或判断 Agent 是否启用 |
| guide | 工作流指南或 Context 索引，输出相对路径 |
| repositories | 仓库短名到工作区内相对路径的映射，只展示声明，不检出或推断仓库身份 |
| statusAliases | 将额外状态精确映射到内置英文值，禁止改写内置状态 |
| checks | 检查 ID 到描述和命令参数数组的映射 |

配置中的资料路径相对于所选工作区根，跨平台使用正斜杠。不使用绝对路径、上级目录或远程 URL。共享规则可由团队维护版本化文件，使用方选择要采用的版本放入自己的工作区。CLI 更新不会改写这些文件。

## 任务模板和仓库清单

`wk inspect` 会在内存中试填模板并检查引用的清单。文件大小上限各为 64 KiB。查询任务时无需读取这两个文件。

- 模板用 UTF-8 保存，开头保留一个计划中状态。创建时将 `<task-id>` 和 `<任务名称>` 替换为任务 ID。旧模板开头的 `- 当前状态（候选值）` 变为 `- 当前状态：计划中`，`- 下一步（说明）` 和 `- 下一步：<说明>` 变为空的下一步。其余专业章节按原模板保留。见[示例任务卡](../examples/team/templates/task/TASK.md)。
- [仓库清单](../examples/team/workspace.json) 使用 `schemaVersion: 1` 和 `repos` 数组。取每项 `id` 的最后一段作为短名，`path` 为工作区内相对路径。短名冲突时报告错误。仅展示声明，不递归读取其他工作区，也不接管原项目的路径覆盖和 Git 身份检查。

## 外部检查

```json
{
  "schemaVersion": 1,
  "checks": {
    "tools": {"description": "查看 Git 版本", "command": ["git", "--version"]}
  }
}
```

检查 ID 遵循任务 ID 的字符规则。先用 `wk inspect` 核对实际命令。命令数组第一项为程序，后续为逐个参数，不自动通过 shell 解释。外部程序以调用者身份运行，继承本机环境，可能写文件或访问网络。仅对可信项目主动运行。命令与参数在 inspect 可见，请勿写入凭据。Windows 使用可执行程序名，脚本应显式指定对应的解释器。
