# 工作环境与命令

[English](usage.md) · [首页](../README.zh-CN.md)

## 从哪里开始

运行 `wk`。向上查找最近的 `workspace-kit.json`，在 Git 仓或 worktree 的 .git 边界停止。没有配置时说明如何初始化。`--root DIR` 精确打开指定工作区根，从根视角查询。进入独立工程时要回到外层任务，可显式传根和任务 ID。无需为普通子目录生成说明文件。

- `wk --help` 查看命令。`wk task update --help` 查看更新选项。先写命令和位置参数，再写选项。
- `--lang en|zh|auto` 选择语言，依次参考 WK_LANG、LC_ALL、LC_MESSAGES、LANG、系统地区。生成的指引和模板沿用创建时的语言。切换语言不会翻译已有材料。
- `--json` 指定 [JSON v2](client.zh-CN.md)。`wk version` 返回程序版本。

## 工作区

| 命令 | 行为 |
| --- | --- |
| `wk workspace init --name studio` | 在已有目录建立 README.md、AGENTS.md、workspace-kit.json、context/。已有普通说明文件保留，已有配置拒绝覆盖 |
| `wk workspace link notes ../notes` | 登记另一个已经初始化的工作区。相对路径从本工作区根计算 |
| `wk workspace list` | 查看直接关联。不会展开对方的任务或能力 |
| `wk workspace unlink notes` | 仅删除本地关联记录 |

保留已有 AGENTS 时，检查其中是否已有「启动时执行 wk」的引导。Git 不保存空目录。共享检出应提交一份真正有用的 context 文档或重新建立这个空目录。共享配置中的路径会随文件提交，跨机器优先使用相对位置。根据项目策略排除 `/workspace-kit.local.json`、`/repos/`、`/task/*/repo/`、`/task/*/local/` 和 `/archive/*/local/`。不要把私有材料写进任务摘要。

领域可在 `domains/<id>/AGENTS.md` 介绍资料、方法与工具。其他目录可以保持空缺。工作区根只提示入口，任务优先显示本卡关联的领域。导航可用不代表内容已读或已获授权。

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

- ID 为 1 到 80 位小写 ASCII 字母、数字、短横线和下划线，以字母或数字开头。正式任务和子任务都需要人的建卡授权。子任务仍在 `task/<id>`，仅在子卡写 Parent。归档和恢复独立于状态，不级联。移动前先妥善处理 repo/ 内的工作副本。归档卡只读，恢复后可更新。
- `new` 和 `update` 接受 `--parent`、`--owner`、`--domain`、`--related research,design`、`--repos api,web`。领域需有对应目录，仓库先登记。更新时用空值解除关联。`list` 可按 `--status`、`--kind`、`--query`、`--domain`、`--parent` 筛选。
- `show` 和 `update` 在任务目录内可省略 ID。`show` 显示原卡，`--handoff` 提供本轮摘要、链接与交接提示。修改前读取 revision，确认后带 `--if-match REV` 执行，以免覆盖别人的新版本。`--dry-run` 仅预览。状态为 planned、active、blocked、review、done。
- 头部是首个二级标题或代码围栏之前的 Markdown 列表。标题、状态和类型必填。字段仅出现一次，支持 Status/当前状态、Kind/类型、Next/下一步、Owner/负责人、Parent/父任务、Domain/主领域、Related/关联领域、Repos/仓库。正文直接编辑。`## 本轮工作` 或 `## Current work` 是接续摘要来源。完整卡上限 16 MiB，卡头上限 64 KiB。

## 模板

| 类型 | 默认目录 |
| --- | --- |
| general | 只建 AGENTS.md 和 TASK.md |
| dev | docs、repo、test、local |
| debug | docs、test、local |
| research | docs、output、local |

默认 general。自定义模板见 [article](../examples/team/templates/task/article/TASK.md)。在 `templates/task/<kind>/` 放置含标题和计划中状态的 TASK.md。可选 AGENTS.md 在基础任务指引后追加。其他普通 UTF-8 文件随目录复制，`<task-id>` 在任务卡与附加文件中替换。空目录可写进 directories.txt，每行一条相对路径。模板不执行脚本，拒绝链接、隐藏项、嵌套工作区标记和越界路径。上限 512 项，每个文件 64 KiB，总计 4 MiB。

同名模板覆盖内置目录与卡片。以后修改模板不会重新渲染原任务。推荐目录有明确用途，缺失时不报错。工具创建的任务 local/ 自带忽略规则。脚本、正式回归和交付物在授权范围内回到相应的长期维护位置。

## 仓库和检查

```sh
wk repo add api example/api
wk repo list
wk repo path api
wk task update export --repos api
wk repo status --task export
wk check
wk check --git
```

`wk repo remove api` 只撤销登记，仍有关联时先解除。默认 `repos/api`，本机覆盖示例为 `workspace-kit.local.json` 中的 `{"repositories":{"api":"../local-api"}}`。明确关联后，任务目录内已存在的 `repo/api` 优先。查询不会创建检出。`repo list/path/status` 通过 `--task ID` 明确切换到任务副本。

`repo status` 读取本地 Git 仓根、origin 的 owner/repo 后缀、分支、提交与工作树。上游差异仅反映本机引用。该核对不验证服务器身份。`wk check` 验证结构、关系和模板。卡片中指向 docs、test、output、local 的简单文件链接若缺失会给出警告，不阻断检查。`--git` 额外调用本机 Git 核对已登记仓库与活动任务引用的副本，未检出也会失败。`wk check run NAME` 运行配置中显式选择且已审阅的命令数组，工作目录为根。不会自动运行外部检查。
