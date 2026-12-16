# Desk 703 维护指南

Desk 703 负责 Workspace Kit 的通用规范、命令行、兼容性测试、问题处理与版本维护。后续维护从本仓的 [AGENTS.md](../AGENTS.md) 开始。

使用方选择具体版本，自行维护工作流配置、目录约定、模板、专业 Skill 和验收。需要跨项目复用的新行为，先提供可共享的最小样例和预期 JSON，再在本仓实现。不要将实际工作区、公司内部规则、个人任务、机器路径或访问凭据写入测试。

## 工程结构

| 位置 | 维护内容 |
| --- | --- |
| `internal/workspace` | 受工作区根约束的文件访问、配置合并、任务摘要、创建操作和外部检查 |
| `cmd/wk` | CLI、工具版本、输出与退出码 |
| `examples/team` | 无需业务仓即可运行的双层配置样例 |
| `docs` | [工作流约定](usage.md)、[JSON v1 客户端接口](client.md)和维护入口 |
| `scripts/build.sh` | 在 macOS 或 Linux 上生成多平台构建包 |
| `.github/workflows/test.yml` | macOS、Linux、Windows 三平台测试，推送且测试通过时生成构建包 |

Go 核心保持标准库依赖，便于构建独立文件。工作流通过 JSON 和命令参数数组扩展，调用方可自由选择项目所需的脚本语言。没有后台服务、全局项目登记或自动更新。

## 修改与验证

从选定基线建立独立分支。Git 标题与正文使用中文。改变工作流配置或输出协议时，更新示例及兼容性测试。新版本在 `cmd/wk/main.go` 更新 CLI 版本。破坏兼容性时另定协议版本，先写清迁移方式和保留旧版的方法。

```sh
go test ./...
go vet ./...
go run ./cmd/wk prime --root examples/team --json
go run ./cmd/wk inspect --root examples/team
sh scripts/build.sh
```

## 获取和核对工具

从 [Actions](https://github.com/desk703/workspace-kit/actions/workflows/test.yml) 选择目标提交对应的成功运行，下载 `workspace-kit-<commit>`。CI 构建包保留 14 天。长期复用可固定 Git 提交，从干净检出重新构建。业务仓只需在工具说明中记录采用的版本和来源，保留上一版以便切回。

| 操作系统 | Intel 或 AMD 64 位 | ARM 64 位 |
| --- | --- | --- |
| macOS | wk-darwin-amd64.tar.gz | wk-darwin-arm64.tar.gz |
| Windows | wk-windows-amd64.zip | wk-windows-arm64.zip |
| Linux | wk-linux-amd64.tar.gz | wk-linux-arm64.tar.gz |

先解压 CI 的外层压缩包。在 macOS 或 Linux 中运行 `shasum -a 256 -c SHA256SUMS`，在 Windows PowerShell 中运行 `Get-FileHash .\wk-windows-amd64.zip -Algorithm SHA256` 并与同批清单对应行核对。解压所选平台文件后运行 `wk version`。归档文件的校验和只针对同一批构建。

当前分发范围为源码和 CI 构建包。构建包没有做平台发行签名或公证。公开发行、组织权限调整与开源许可单独决定。
