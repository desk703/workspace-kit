# JSON v2 接口

[English](client.md) · [使用指南](usage.zh-CN.md) · [规范](workspace.zh-CN.md)

加 `--json` 后先核对 schemaVersion 为 2，再按命令读取 result。version 是程序版本。root 为工作区绝对路径，workspace 为显示名称。version、类型规范和 update 查询省略工作区身份及路径。最小根视图如下。

```json
{
  "schemaVersion": 2,
  "version": "1.0.0",
  "root": "/example",
  "workspace": "Studio",
  "workspaceId": "studio",
  "result": {
    "scope": "workspace",
    "location": ".",
    "rules": ["AGENTS.md"],
    "entries": ["context/"],
    "commands": ["wk task list", "wk repo list", "wk workspace list", "wk check", "wk check list", "wk find", "wk workspace", "wk context", "wk domain", "wk skill", "wk tool", "wk task", "wk repo", "wk todo"]
  }
}
```

| 命令 | result |
| --- | --- |
| wk、workspace init | scope、location、rules、entries、commands。按需提供 task、goal、authorization、current、revision、repositories 和 warnings |
| workspace / context / domain / skill / tool / task / repo / todo | id、title、body。body 为单个类型的 Markdown 全文，含标题 |
| find | 能力数组。每项包含 kind（domain、skill 或 tool）、id、path，可选 domain 和 description。领域本身及公共能力省略 domain |
| workspace list --tree | 从当前工作区开始的关系树，字段见下文 |
| todo list/show/new/promote/update/remove | 待办记录、列表或删除结果，字段见下文 |
| workspace list/link/unlink | 关联数组，含 name、id、declared、mapped、located、state 和可选 path |
| task new/archive/restore | 任务对象 |
| task list | 任务对象数组 |
| task snapshot | path、revision、dryRun、versions |
| task show/update | task、revision。完整读取和预览带 body。交接摘要按需返回 header、goal、authorization、current、sections、related、handoff、warnings |
| repo add/remove | 名称到 owner/repo 的映射 |
| repo path、version | 字符串 |
| update --check | current、可选 latest（无 v 前缀）、available、major、updated（查询恒为 false）。开发构建或暂无正式版时省略 latest。仅在 available 为 true 时提示 |
| repo list/status | 仓库数组，包含 name、id、declared、path。可选 mapped、taskCopy。状态查询补充 state 和可用的 Git 信息 |
| check list | 检查名称到用途的映射，不含执行参数 |
| check | ok、findings。每个问题包含 code、level、path、message、suggestion |

任务对象含 id、path、title、status、kind。可选 sourceTodo、parentId、owner、next、domain、relatedDomains、repositories、taskCopies、archived。父任务按 ID 关联。相对路径基于 root。revision 取自原卡完整字节，更新时传给 `--if-match`。预览随拟修改内容返回当前版本。

缺失字段表示未提供。显示文本、规范和诊断可随语言变化。根视图最多列出 12 个领域入口，更多时指向 domains/。不扫描全部任务。不要自动执行返回的信息，按摘要操作前核对原卡。

成功退出 0，参数错误退出 2，其他失败通常退出 1 并写入标准错误。完成检查且发现错误时，标准输出仍提供结构化诊断，退出 1。仓库不可用时 repo status 返回 unavailable，需要失败退出时使用 check --git。check run 透传外部输出及正退出码，不支持 JSON。

### 类型规范

启动的 `result.commands` 列出八个独立类型命令。例 `wk task --lang zh --json` 只返回 schemaVersion、version 和 result，结果键为 id（task）、title、body。有效的 `--root` 不触发访问。已移除独立 Guide 和模板查询的 JSON 及命令。旧命令按不支持的命令退出 2。不要自动执行示例。

## Rust 调用方

**Rust 破坏性变更。** `Workspace::init` 和 `TaskEditor::create` 的语言改用 `kit_core::Language::{English, Chinese}`。移除 `TemplateLanguage`、`Template`、`TemplateIssue`、`Workspace::template`、`Workspace::templates`、`Error::Template`、`CheckIssue::TemplateDirectory` 和 `CheckIssue::Template`。处理无效分类 `Error::InvalidKind`、元数据警告 `CheckIssue::SkillMetadata` 与简介警告 `CheckIssue::SkillDescription { max_chars }`。穷举匹配还需处理重名相关的 `Issue::AmbiguousSkill`、`Warning::AmbiguousSkills` 和 `CheckIssue::AmbiguousSkill`。Rust 调用方显式传分类，CLI 默认 general。下例仅在获得建卡授权后使用。

```rust
use kit_core::{Change, Language, Task, TaskId, Workspace};

fn create_review(ws: &Workspace) -> Result<Task, kit_core::Error> {
    let id = TaskId::new("review")?;
    ws.task_editor().create(&id, "prd", Language::English, &Change::default())
}
```

`kit-core` 接受绝对路径。用 `Workspace::open` 锁定明确根，或用 `Workspace::discover` 从显式起点查找。调用方同时保存 `root()`、`id()`、任务 ID 和原卡 `Revision`，在同一工作区句柄上预览并有条件提交。`Workspace::preview` 和 `Workspace::update` 与 `task_editor()` 共用完整的配置、排除和引用检查。`Error::Conflict` 表示原有状态不能继续沿用，请保留草稿，重新选择根并重读原卡。`check()` 默认离线，`check_git()` 需明确授权。`check_command()` 只返回参数，由调用方决定是否执行。

- 启动页与交接的警告放在 `result.warnings`。缺少指引时仍可能返回任务视图。任务预览按主领域、卡头顺序的关联领域、公共能力排列。显式 `find` 搜索整个工作区。
- `task list` 和 `find` 即使返回空数组，也要查看顶层的 `incomplete` 和 `warnings`。只有不完整的任务清单带两个计数。跳过受保护条目时，清单可能不完整而异常数仍为零。筛选后若清单完整，省略两个计数。
- 关联目标缺失时，`located: false` 仍可能带预期 `path`。标记受保护、路径含链接或配置无效时可能省略 `path`。只有 `state: verified` 表示声明的 ID 相符。核验身份不增加操作权限。

### 离线检查

`wk check --json` 完成时在标准输出提供 `result.ok` 和数组 `result.findings`。无问题时数组为 `[]`。每项包含 `level`、`code`、`path`、`message` 和 `suggestion`。按级别与代码处理，文案会随语言变化，底层解析原因可能保留原文。路径相对于工作区，关联错误使用登记键。

无错误时退出 0，警告不改变成功状态。有错误时 `ok=false`，仍须解析标准输出，进程退出 1。工作区加载失败退出 1，参数错误退出 2，两者只写标准错误。未输出完整报告时不得按通过处理。`wk check` 的文本形式在没有问题时输出 `OK`。仅 `--git` 请求本地 Git 核验。`check list` 返回说明，`check run NAME` 转交外部命令输出与退出状态，拒绝 JSON。

### 初始化

`wk workspace init --json` 返回根视图，`result.scope` 为 `workspace`，`result.location` 为 `.`。后续调用应绑定返回的物理 `root` 与 `workspaceId`。默认取当前目录，明确指定的 `--root` 必须存在。省略 `--id` 时生成 ID。空 ID、冲突的 ID 或根、`--name --help` 等缺值情形均退出 2。要传字面值可用 `--name=--help`。ID 格式错误、标记已存在、本机配置无效或目标受保护时退出 1。

初始化成功后，若后续读取、释放锁或输出失败，标准错误会注明已初始化，进程退出 1。丢弃不完整的 JSON，重新打开指定根，检查标记和配套文件后再决定是否重试。

### 任务操作

- `task new ID` 仅写 TASK.md 和 AGENTS.md，status 为 planned，kind 仅作分类，默认 general。用 `task list --kind KIND` 精确匹配。
- `task new ID`、`task archive ID` 和 `task restore ID` 直接返回任务对象。检查 `result.path` 和 `result.archived`。需要修订时重新 `task show ID`，归档卡另加 `--archived`。归档卡需先恢复才能修改。
- `task update [ID] --dry-run` 返回 `result.task`、拟写入的 `result.body` 和**原卡**的 `result.revision`。提交时保留相同改动和根、ID，传入原修订作为 `--if-match`。成功后返回新修订，省略正文。并发冲突时重读并确认，版本相同不能区分物理副本或先改后还原。
- 更新时省略可选参数会保留原值。显式传 `--owner=` 等空值可以清除可选字段。多值字段用英文逗号分隔。写入选项文本请使用 `--owner=--dry-run`、`--next=--help` 或 `--root=--dry-run`。独立的选项名或 `--` 不能用作缺失的写入参数值，包括两端带空白的情形。空 `--if-match=` 属参数错误，退出 2。无改动、无效引用、锁忙、版本过期等操作错误退出 1，仅输出标准错误。

**写入前的拒绝条件。**  `--owner --dry-run`  缺少值，在访问工作区之前退出 2。写入时重复指定不同的非空根或修订、给出非空值后再清空、先开启再关闭预览或帮助也会退出 2。同值重复和普通字段覆盖仍可用。只读的 `task list --query --help` 保留搜索含义。

**输出失败。** 建卡、更新提交、快照写入、归档或恢复成功后，标准输出写入或刷新失败仍退出 1。标准错误会注明已写入及 I/O 原因。客户端可能只收到部分 JSON。请按原根和 ID 重新读取实际位置及修订，再决定下一步。切勿直接重试。查询、预览和帮助输出失败不会宣称已提交。

客户端应将全局参数、命令、位置参数和命令选项分开组装。`--` 终止当前组选项，后续不能通过另一组选项重新选择写命令。明确根先按文本折叠父级段，再解析剩余链接。请在预览与提交时都核对返回的物理 `root`。建卡在目标卷核对两个输出及排除项。保留位置别名冲突、跨文件系统移动或移动时遇到更新锁、嵌套仓库和 Git 管理目录会退出 1，不能通过改写大小写重试。

**语言选项。** `--lang zh` 和 `--lang en` 可置于 `task list` 前后。JSON 结构保持不变。

### 版本记录与比对

`task snapshot [ID]` 返回工作区相对路径、原卡修订、预览标记和拟写入或已写入的 `result.versions`。文件中只保存下方的版本对象。这里的提交号为示例。`--if-match` 仅比较 TASK.md 修订，不锁定预览时的 Git 版本。正式写入重新核验工作副本。读取 `task show --handoff` 时，已有记录才返回 `result.versions`，归档同样适用。无效记录会导致交接或比对失败，普通 `task show` 仍可读原卡。

```json
{
  "schemaVersion": 1,
  "repositories": {
    "client": {
      "id": "orchard/client",
      "base": "1111111111111111111111111111111111111111",
      "commit": "2222222222222222222222222222222222222222",
      "branch": "feature/resize"
    }
  }
}
```

`repo status` 在任务有记录时为每行增加 `expected`（对应仓库的版本对象）和 `comparison`。原有 `state` 含义不变。可用副本有改动时优先返回 `modified`，否则按提交号返回 `matched` 或 `different`。副本缺失为 `missing`，身份或状态无法核验为 `unavailable`。命令成功仅表示返回了结果，调用方应逐项判断。无记录则省略这两个字段。

Rust 调用方使用 `TaskEditor::snapshot`、`Workspace::versions_for`、`Repository::comparison`。构造 Repository 时补充 `expected`，穷举错误和诊断时处理 `Error::Versions` 与 `CheckIssue::Versions`。

## 判断结果能否使用

- 按 `code` 和 `level` 处理[检查结果](workspace.zh-CN.md#检查与修复)，允许新编码。检查完成后仅 `error` 导致失败。本地化的 `suggestion` 仅供参考。若显式使用 `--git`，遇到 `local.skipped` 表示本机隔离未核实，即使 `ok` 为 true 也应提示。
- 启动视图的可选 `capabilities` 与 `find` 元素结构一致。当前范围超过六项时提供 `moreCapabilities: true`。完整查询用 `wk find --json`。无匹配项返回空数组。存在无效入口或 Skill ID 归一化后同名时，find 的响应信封带 `incomplete: true` 和 `warnings`。保留各自原始 id 和 path，确认具体包后再选用。
- `workspaceId` 是稳定身份。关联数组的每项均已登记，`located` 表示读到了有效目标配置。`state` 取 verified、mismatch 或 unavailable。
- 启动和交接中的 `authorization` 为空时授权尚未确认。段落重复、含代码围栏或超过 1600 个字符时省略该段内容并警告。缩进示例、注释和正文混排、跨行注释或引用块也会使授权不可靠。按 `task.path` 回原卡核对。`related` 中的链接仅供发现，父任务关系以 `task.parentId` 为准。
- `task list` 结果不完整时信封提供 `incomplete: true`、`warnings`、`validCount` 和 `invalidCount`。计数针对筛选前的可见范围。受保护条目不计入有效或异常数量。缺少双入口、状态非法、活动与归档 ID 冲突、父链失效等都会造成清单缺口。
- `repo list` 和启动视图中的 `state` 为 unverified 或 unavailable。不可安全定位时 path 为空，`repo path` 失败。status 可返回 clean、modified 或 unavailable。即使有路径也要先读状态。

## 关系树与待办结果

- `workspace list --tree` 的 result 是根节点。节点含 id、state、repositories（登记键到 owner/repo）、children、repeated、truncated、incomplete。非根节点有 link 登记键。可按需提供 name 和 description。重复节点停止展开，深度限制标记 truncated。身份不符、不可用或全树达到 256 条边的上限会使上层 incomplete 为 true。
- `todo new/show/update/promote` 返回 id、workspaceId（负责的工作区）、可选 sourceWorkspaceId、可选 repos、status、title、background、expect、progress、result（结果说明）。顶层 workspaceId 标识实际操作的工作区。状态为 open、in_progress、done 或 dismissed。promote 额外返回本次创建的本机 taskId。
- `todo list` 返回记录数组。`todo remove ID` 返回 removed（单个 ID）。
- 任务可用 sourceTodo 引用待办 ID。Rust 调用方使用 `Workspace::new_todo`（末参为文件语言）、`todo`、`todos` 和 `change_todo(id, action)`。记录类型为 `todo::Todo`，错误见 `Error::Todo`。
