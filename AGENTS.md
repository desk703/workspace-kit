# Workspace Kit

从仓库根目录运行 `wk`。未安装本分支版本时用 `go run ./cmd/wk`。先读 [README](README.zh-CN.md)、[维护指南](docs/maintenance.zh-CN.md) 与 [设计说明](docs/design.md)。只按人的明确要求或授权建立正式任务，子任务同样适用。

- 目录与工作关系放在 `internal/workspace`，命令参数、展示与退出码在 `cmd/wk`。保持查询只读、离线。只有明确选择才运行本机 Git 或受信任的外部检查。
- 同步中英文说明、示例和 JSON 契约。只使用虚构样例和临时目录验证写操作。不要提交真实业务资料、本机配置、凭据或用户任务。
- 日常运行 `wk check run verify` 或 `go run ./scripts/check.go`。版本交付前按[开发回归方案](docs/acceptance.md)运行 `wk check run regression` 或 `go run ./scripts/check.go -regression`，检查报告中的失败、跳过和观察项。复用 examples 和既有 Go 测试，所有写操作仅在临时副本执行。改动用例要单独说明行为依据与前后结果，禁止为消除失败直接重写预期。
- 打包使用 `sh scripts/build.sh`，包含完整回归。提交标题和正文使用中文，发布另行授权。
