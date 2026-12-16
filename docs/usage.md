# 配置与命令

显式 `--root DIR` 只使用指定目录。否则从当前位置向上查找最近的 `workspace-kit.json`，到 Git 仓库或 worktree 的 `.git` 边界为止。未匹配时沿用当前目录，坏配置直接报错。`init` 只初始化显式目录或当前目录。进入嵌套业务仓后，操作外部工作区请同时传目录和任务 ID。启动、配置、任务和 Skill 查询不会执行已声明的检查。

| 命令 | 行为 |
| --- | --- |
| `wk version` | 显示 CLI 版本 |
| `wk prime` | 统计所有任务，最多展示五张未完成且状态明确的卡 |
| `wk task list` | 所有任务摘要，含已完成和状态不明的卡 |
| `wk inspect` | 查看合并后的工作流入口、Skill 路径、已声明仓库及检查 |
| `wk init` | 在已有目录创建最小配置，已有文件时停止 |
| `wk task new first-review` | 创建新的任务目录和计划中任务卡，遇到同名目录停止 |
| `wk check run tools` | 在工作区根运行一个已声明的外部检查 |

除 `check run` 外，均可在命令末尾加 `--json`。新任务 ID 由小写英文字母、数字、连字符、下划线组成，首位为字母或数字，最多 80 个字符。避开操作系统保留名称。

## 恢复与交接

- `wk workflow [task|skill|review]` 读取工具内置方法和当前仓入口。`wk inspect` 标明版本、根目录、配置文件、指南及选择表。
- `wk task list --query 关键词 --status review` 对 ID 和标题摘要做不区分大小写的子串匹配，筛选条件可单独使用。计数仍覆盖全部卡片。
- `wk task new ID` 同时创建 `local/`。`wk task show ID` 输出 UTF-8 原文。`wk task prime ID` 输出路径、版本摘要、卡头和唯一的 `## 本轮工作` 或 `## Current work` 段，各段最多 1600 字符。列出至多 12 个章节标题、12 个显式任务链接和已有 NEXT.md 入口，不自动读取链接目标或历史正文作为当前决定。单卡显式读取上限 16 MiB。
- `wk task prime ID --handoff` 在同一摘要后附交接核对项。标出当前输入和排除的候选、复现条件、证据、未验范围与接收决定，避免推断授权。跨机器使用时另给可访问的取件引用。
- 当前目录位于已配置仓的任务目录内时，show、prime 和 update 可以省略 ID。不会根据时间、分支或其他会话自动选择。
- `wk task update ID --status active --next "复验" --if-match REV` 用读取结果的 revision 保护编辑。状态和下一步可单独更新，`--next ""` 清空下一步。状态仅接受五个内置英文值。保留原卡正文和格式，复合说明、重复或冲突字段需先人工核对。旧卡缺字段时用 `--dry-run` 只读预览，再用 `--add-fields` 明确添加所给字段。JSON 预览的 revision 对应原文件。
- 任务写入用同目录独占 `.wk-update.lock` 暂存、复查后替换。若写入进程被强制终止，先确认无人写入并核对残留文件。外部编辑器不共享此锁，写入前请重读。保留旧版可读的任务标题和状态格式。

## 本地 Skill

`wk skill list` 列出名称、描述和路径，提示已有 AGENTS.md 或 SKILLS.md。`wk skill show NAME` 显示原文。用 `wk skill new NAME` 在本仓创建骨架，名称为至多 64 个小写字母、数字和单连字符，首尾不带连字符。填好描述再用 `wk skill check` 检查。只检查含 SKILL.md 的直属目录，跳过纯资源目录。检查 front matter 的 name 与 description，支持简单标量和常用缩进多行文本，不提供完整 YAML 校验。Skill 选择和宿主启用仍由项目与 Agent 决定。

## 直属仓库

`wk repo list` 和 `wk repo path NAME` 只解析声明和路径，不保证检出有效。本机 `local_repo_map.json` 若存在，按已声明短名覆盖默认路径，允许本机绝对路径及相对工作区根的路径。先检查本机映射，避免指向不受信任的目录。工具不读取其他工作区的清单。

`wk repo status [NAME]` 对选中的本地 Git 检出核对仓根与清单的 owner/repo 后缀，报告实际分支、提交、修改和已知上游差异。缺失、身份不符或命令失败时显示 unavailable。仅读取本地引用，不抓取远端，不同步工作树，不检查嵌套子模块。应对照任务卡里的实际工作副本与版本另行核对。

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

- 状态字段支持 `- Status: active`、`- 当前状态：进行中` 或 Markdown 双列表格 `| 当前状态 | 进行中 |`。下一步对应 `Next` 或 `下一步`。
- 只保留一个当前状态，值独占字段。缺失、重复或未映射的值计为 `unknown`，不依据文件时间、提交、归档或任意正文判断进度。
- 同一状态按任务目录名排序。读取直属非隐藏任务目录内的普通 `TASK.md` 文件，跳过链接卡片、链接任务目录和嵌套的过程文件。默认目录不存在时返回空列表。显式指定的任务目录不存在时另附警告。单卡读取或编码错误会报告路径并计入 `unknown`，其他卡照常返回。整个目录无法读取时命令失败。
- 旧卡支持「状态」、加粗字段名、全角空格和句号分隔。状态值以完整一句「已完成。」开头且没有冲突状态时可识别为完成。「已完成初步验证」和「已合并」仍需核对。只在续做或复查时更新原卡即可。

| 输出与排序 | 内置中文值 |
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
