# JSON v2 接口

[English](client.md) · [命令](usage.zh-CN.md)

加 `--json` 后先核对 schemaVersion 为 2，再按命令读取 result。version 是程序版本。root 为工作区绝对路径，workspace 为显示名称。version 和 update 查询省略后两项。最小根视图如下。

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
    "commands": ["wk task list", "wk task templates", "wk repo list", "wk workspace list", "wk check", "wk check list", "wk find"]
  }
}
```

| 命令 | result |
| --- | --- |
| wk、workspace init | scope、location、rules、entries、commands。按需提供 task、goal、authorization、current、revision、repositories 和 warnings |
| find | 能力数组。每项包含 kind（domain、skill 或 tool）、id、path，可选 domain 和 description。领域本身及公共能力省略 domain |
| workspace list/link/unlink | 关联数组，含 name、id、declared、mapped、located、state 和可选 path |
| task templates | 类型与来源摘要数组。指定 KIND 时返回单个模板，含 card、instructions 和可选的 directories、files |
| task new/archive/restore | 任务对象 |
| task list | 任务对象数组 |
| task show/update | task、revision。完整读取和预览带 body。交接摘要按需返回 header、goal、authorization、current、sections、related、handoff、warnings |
| repo add/remove | 名称到 owner/repo 的映射 |
| repo path、version | 字符串 |
| update --check | current、可选 latest（无 v 前缀）、available、major、updated（查询恒为 false）。开发构建或暂无正式版时省略 latest。仅在 available 为 true 时提示 |
| repo list/status | 仓库数组，包含 name、id、declared、path。可选 mapped、taskCopy。状态查询补充 state 和可用的 Git 信息 |
| check list | 检查名称到用途的映射，不含执行参数 |
| check | ok、findings。每个问题包含 code、level、path、message、suggestion |

任务对象含 id、path、title、status、kind。可选 parentId、owner、next、domain、relatedDomains、repositories、taskCopies、archived。父任务按 ID 关联。相对路径基于 root。revision 取自原卡完整字节，更新时传给 `--if-match`。预览随拟修改内容返回当前版本。

缺失字段表示未提供。显示文本、模板和诊断可随语言变化。根视图最多列出 12 个领域入口，更多时指向 domains/。不扫描全部任务。不要自动执行返回的信息，按摘要操作前核对原卡。

成功退出 0，参数错误退出 2，其他失败通常退出 1 并写入标准错误。完成检查且发现错误时，标准输出仍提供结构化诊断，退出 1。仓库不可用时 repo status 返回 unavailable，需要失败退出时使用 check --git。check run 透传外部输出及正退出码，不支持 JSON。

## 判断结果能否使用

- 按 `code` 和 `level` 处理诊断，允许新编码。检查完成后仅 `error` 导致失败。例如 `discovery.guide`、`capability.unknown-domain` 是错误，`discovery.description` 是警告。开启 `--git` 后，`local.tracked` 是错误，`local.ignore` 是警告。`suggestion` 仅供参考。
- 启动视图的可选 `capabilities` 与 `find` 元素结构一致。当前范围超过六项时提供 `moreCapabilities: true`。完整查询用 `wk find --json`。无匹配项返回空数组。存在无效入口时，find 的响应信封带 `incomplete: true` 和 `warnings`。
- `workspaceId` 是稳定身份。关联数组的每项均已登记，`located` 表示读到了有效目标配置。`state` 取 verified、mismatch 或 unavailable。
- 启动和交接中的 `authorization` 为空时授权尚未确认。段落重复、含代码围栏或超过 1600 个字符时省略该段内容并警告。缩进示例、注释和正文混排、跨行注释或引用块也会使授权不可靠。按 `task.path` 回原卡核对。`related` 中的链接仅供发现，父任务关系以 `task.parentId` 为准。
- `task list` 结果不完整时信封提供 `incomplete: true`、`warnings`、`validCount` 和 `invalidCount`。计数针对筛选前的可见范围。受保护条目不计入有效或异常数量。缺少双入口、状态非法、活动与归档 ID 冲突、父链失效等都会造成清单缺口。
- `repo list` 和启动视图中的 `state` 为 unverified 或 unavailable。不可安全定位时 path 为空，`repo path` 失败。status 可返回 clean、modified 或 unavailable。即使有路径也要先读状态。

[迁移与回退](usage.zh-CN.md#迁移与回退) · [历史命令对照](https://github.com/desk703/workspace-kit/blob/483ee40eb08aea0c09d737244cabee4c174ae6ab/docs/changes.zh-CN.md#脚本切换对照)
