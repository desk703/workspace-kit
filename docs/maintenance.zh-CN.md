# Desk 703 维护指南

[English](maintenance.md) · **简体中文** · [返回首页](../README.zh-CN.md)

Desk 703 负责 Workspace Kit 的通用规范、命令行、兼容性测试、问题处理与版本维护。后续维护从本仓的 [AGENTS.md](../AGENTS.md) 开始。

使用方选择具体版本，自行维护专业资料、协作约定、模板、专业 Skill 和验收。需要跨项目复用的新行为，先提供可共享的最小样例和预期 JSON，再在本仓实现。不要将实际工作区、公司内部规则、个人任务、机器路径或访问凭据写入测试。

## 工程结构

| 位置 | 维护内容 |
| --- | --- |
| `internal/workspace` | 受工作区根约束的文件访问、目录约定与本机映射、任务摘要、创建操作和外部检查 |
| `internal/i18n` | 内置提示与错误的中英文版本，保留原始错误链 |
| `cmd/wk` | CLI、工具版本、输出与退出码 |
| `examples/team`、`examples/team-en` | 无需业务仓即可运行的中英文平铺任务和自定义模板样例 |
| `docs` | [工作流约定](usage.zh-CN.md)、[JSON v2 客户端接口](client.zh-CN.md)和维护入口 |
| [统一验收](acceptance.md) | Go 测试、七个工作区、跨版本对照和 Agent 会话 |
| `scripts/check.go` | 在当前操作系统运行静态检查、单元测试和团队示例 |
| `scripts/build.sh` | 在 macOS 或 Linux 上执行检查、跨平台构建并校验压缩包 |

Go 核心保持标准库依赖，便于构建独立文件。外部检查通过 JSON 和命令参数数组配置，调用方可自由选择项目所需的脚本语言。没有后台服务、全局项目登记或自动更新。

## 修改与验证

从选定基线建立独立分支。Git 标题与正文使用中文。改变工作流配置或输出协议时，更新示例及兼容性测试。新版本在 `internal/workspace/config.go` 更新 `Version` 常量。破坏兼容性时另定协议版本，先写清迁移方式和保留旧版的方法。

在工具仓根目录使用 Go 1.25 或更高版本。检查和打包均在本机显式启动，推送和提交评审不会触发 GitHub Actions。

| 用途 | 已安装 wk | 仅有源码 |
| --- | --- | --- |
| 日常验证，含 Windows PowerShell | `wk check run verify` | `go run ./scripts/check.go` |
| 交付前验证实际程序 | `wk check run regression` | `go run ./scripts/check.go -regression` |
| 完整回归并打包，限 macOS 或 Linux | `wk check run package` | `sh scripts/build.sh` |

两种验证都运行 `go vet` 和不使用结果缓存的 Go 测试。CLI 用例共用七个官方示例。日常在测试进程内执行，交付前调用本次构建的 wk。运行 `go run ./scripts/check.go -race` 可在支持的环境补充竞态检查。通过 `-compare` 对照旧版时只复测旧版 CLI。详见[测试与验收](acceptance.md)。

每次检查的报告保存在 `tests/.runs/latest.json`，不入库。先看本次退出码，再核对报告中的失败、跳过和观察项。源码仓的检查配置不会复制到用户工作区。

打包先通过完整回归，还需要 tar、zip、unzip、shasum，将六份压缩包和 `SHA256SUMS` 写到 `dist/` 并核对。交叉编译只验证能否构建，目标系统运行结果以该系统上的本地验证为准。

## 获取和核对工具

在选定提交的干净检出中运行本地打包命令。交付时记录 `git rev-parse HEAD` 和 `go version`，随目标平台包提供同批校验清单。业务仓只需在工具说明中记录采用的版本和来源，保留上一版以便切回。

| 操作系统 | Intel 或 AMD 64 位 | ARM 64 位 |
| --- | --- | --- |
| macOS | wk-darwin-amd64.tar.gz | wk-darwin-arm64.tar.gz |
| Windows | wk-windows-amd64.zip | wk-windows-arm64.zip |
| Linux | wk-linux-amd64.tar.gz | wk-linux-arm64.tar.gz |

拿到全部六份包时，在 macOS 或 Linux 的包目录运行 `shasum -a 256 -c SHA256SUMS`。只有单个包时，在 macOS 或 Linux 中运行 `shasum -a 256 wk-darwin-arm64.tar.gz`，或在 Windows PowerShell 中运行 `Get-FileHash .\wk-windows-amd64.zip -Algorithm SHA256`。请按实际文件名替换示例，并与同批清单对应行核对。解压所选平台文件后运行 `wk version`。归档文件的校验和只针对同一批构建。

本仓公开源码，当前版本从 `main` 构建。打包脚本仅生成本地文件，不执行平台发行签名、公证或上传。仓库尚未指定开源许可证。

[回归用例与独立会话验收](acceptance.md)
