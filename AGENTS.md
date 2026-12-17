# Workspace Kit

Desk 703 在本仓维护跨平台工具、文件格式、JSON 契约和兼容性测试。先读 [README](README.md) 和 [维护约定](docs/maintenance.md)。工作区的业务规则、真实任务和本地配置由使用方持有。

- 从本仓启动可以用 `go run ./cmd/wk prime` 查看本地摘要。任务按需在 `task/<id>/TASK.md` 留档。
- 新行为优先放在 `internal/workspace`，命令入口只处理参数、输出和退出码。Go 标准库优先。变更输出时核对已有客户端能否继续读取。
- 在本地运行 `wk check run verify`，未安装 wk 时用 `go run ./scripts/check.go`。需要构建包时在 macOS 或 Linux 运行 `wk check run package`，自带检查。只在临时目录与自建样例验证写操作。保持查询离线、只读，外部命令必须由调用方主动选择。
- 变更通用规则时同时更新文档和样例。禁止提交真实工作区、机器路径、凭据或用户任务。Git 提交说明用中文。
