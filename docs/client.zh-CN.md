# JSON v2 接口

[English](client.md) · [命令](usage.zh-CN.md)

加 `--json` 后先核对 schemaVersion 为 2，再按命令读取 result。version 是程序版本。root 为工作区绝对路径，workspace 为显示名称。版本查询省略后两项。最小根视图如下。

```json
{
  "schemaVersion": 2,
  "version": "2.0.0",
  "root": "/example",
  "workspace": "Studio",
  "result": {
    "scope": "workspace",
    "location": ".",
    "rules": ["AGENTS.md"],
    "entries": ["context/"],
    "commands": ["wk task list", "wk task templates", "wk repo list", "wk workspace list", "wk check"]
  }
}
```

| 命令 | result |
| --- | --- |
| wk、workspace init | scope、location、rules、entries、commands。按需提供 task、current、revision、repositories 和 warnings |
| workspace list/link/unlink | 名称到关联位置的映射 |
| task templates | 类型与来源摘要数组。指定 KIND 时返回单个模板，含 card、instructions 和可选的 directories、files |
| task new/archive/restore | 任务对象 |
| task list | 任务对象数组 |
| task show/update | task、revision。完整读取和预览带 body。交接摘要按需返回 header、current、sections、related、handoff、warnings |
| repo add/remove | 名称到 owner/repo 的映射 |
| repo path、version | 字符串 |
| repo list/status | 仓库数组，包含 name、id、declared、path。可选 mapped、taskCopy。状态查询补充 state 和可用的 Git 信息 |
| check | ok、findings。每个问题包含 level、path、message |

任务对象含 id、path、title、status、kind。可选 parentId、owner、next、domain、relatedDomains、repositories、archived。父任务按 ID 关联。相对路径基于 root。revision 取自原卡完整字节，更新时传给 `--if-match`。预览随拟修改内容返回当前版本。

缺失字段表示未提供。显示文本、模板和诊断可随语言变化。根视图最多列出 12 个领域入口，更多时指向 domains/。不扫描全部任务。不要自动执行返回的信息，按摘要操作前核对原卡。

成功退出 0，参数错误退出 2，其他失败通常退出 1 并写入标准错误。完成检查且发现错误时，标准输出仍提供结构化诊断，退出 1。仓库不可用时 repo status 返回 unavailable，需要失败退出时使用 check --git。check run 透传外部输出及正退出码，不支持 JSON。
