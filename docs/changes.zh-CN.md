# Workspace Kit 升级说明

[English](changes.md) · **简体中文** · [返回首页](../README.zh-CN.md)

运行 `wk version` 核对正在使用的版本。这里按命令行版本记录变化，Git 标签只覆盖早期版本。要试用子任务，请按[构建步骤](../README.zh-CN.md#先试一次)从 `main` 编译。

## 1.2.0 · 命令行支持英文和简体中文

从 `main` 重新构建后，运行 `wk --lang en --help` 或 `wk --lang zh --help` 试用。默认跟随系统，也可以用 [`WK_LANG` 固定语言](usage.zh-CN.md#界面语言)。脚本请使用 `--json`。JSON v1 的字段和状态值不变，内置说明统一用英文。新建 Skill 的内置模板改用英文，校验仍能识别旧的中文占位符。

## 1.1.0 · 在子任务目录里接续

一个主任务可以带一层子任务。主任务列表仍然只统计主任务，子任务各有自己的状态、负责人和下一步。客户端可以继续读取 JSON v1，按需使用新增的类型和负责人字段。

**先升级所有会写入任务卡的工具，再启用子任务。** 旧版从子目录启动时可能把父卡当作当前任务。升级后可在仓库根目录用自带样例核对。

```sh
go run ./cmd/wk task list --root examples/team --parent first-review
go run ./cmd/wk task prime first-review/sources --root examples/team --handoff
```

第一条命令应列出「核对选题来源」和「校对选题大纲」。第二条只交接「核对选题来源」，下一步是补齐第二项的出处。

## 1.0.0 · 交接与条件更新

- 用 `wk task prime <id> --handoff` 查看进度、证据入口和待核对事项。旧卡缺少明确决定时，保留原文并标明需要核对的部分。
- 用 `wk task update` 修改卡头。写入前可先用 `--dry-run` 预览，再用 `--if-match` 指定读到的版本。外部编辑器不共享工具的文件锁。
- 公共操作指南随工具交付。项目继续维护自己的模板、权限、专业规则与检查命令，原有配置和 JSON v1 仍可使用。

详见[命令说明](usage.zh-CN.md)和[客户端接入](client.zh-CN.md)。
