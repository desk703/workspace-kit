# 配置与命令

命令默认以当前目录为根。可用 `--root DIR` 传入已有目录。wk 只处理所选根，不向上找父仓，也不通过全局项目表发现其他工作区。查询时不会执行项目代码。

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

## 任务卡

每个任务使用独立的目录。把下面的内容保存为 `task/first-review/TASK.md` 即可被发现。

```markdown
# 确认首批交付范围

- 当前状态：进行中
- 下一步：编辑核对清单，确认缺少的输入

## 验收

确认范围后在原卡记录决定和依据。
```

摘要位于文件开头，支持 UTF-8、BOM 和 CRLF。只取二级及更深标题或代码围栏前的内容。建议把目标、历史和证据放在二级标题下。标题和下一步在摘要中各最多展示 100 个字符。正文保留原样。摘要区应小于 64 KiB。

- 状态字段支持 `- Status: active`、`- 当前状态：进行中` 或 Markdown 双列表格 `| 当前状态 | 进行中 |`。下一步对应 `Next` 或 `下一步`。
- 只保留一个当前状态，值独占字段。缺失、重复或未映射的值计为 `unknown`，不依据文件时间、提交、归档或任意正文判断进度。
- 同一状态按任务目录名排序。读取直属非隐藏任务目录内的普通 `TASK.md` 文件，跳过链接卡片、链接任务目录和嵌套的过程文件。任务目录不存在时返回空列表。有读取错误时命令失败。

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
3. 工作区配置的非空路径覆盖共享值。别名、检查和仓库映射按键合并，同名检查整体替换。`name` 和 `workflow` 仅可在工作区配置声明。

| 字段 | 含义 |
| --- | --- |
| tasksDir | 任务父目录 |
| skillsDir | 查找直接子目录中的 SKILL.md，只展示入口，不加载正文或判断 Agent 是否启用 |
| guide | 工作流指南或 Context 索引，输出相对路径 |
| repositories | 仓库短名到工作区内相对路径的映射，只展示声明，不检出或推断仓库身份 |
| statusAliases | 将额外状态精确映射到内置英文值，禁止改写内置状态 |
| checks | 检查 ID 到描述和命令参数数组的映射 |

配置中的资料路径相对于所选工作区根，跨平台使用正斜杠。不使用绝对路径、上级目录或远程 URL。共享规则可由团队维护版本化文件，使用方选择要采用的版本放入自己的工作区。CLI 更新不会改写这些文件。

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
