# 开发与验收

[English](development.md) · [使用指南](usage.zh-CN.md) · [工作区规范](workspace.zh-CN.md) · [JSON v2](client.zh-CN.md)

在源码根使用 Go 1.25+ 和 Git。无需预装 wk。用户的 `wk check` 检查所在工作区，开发验证直接使用 Go。

## 如何修改

以[检查规范](workspace.zh-CN.md)为 `wk check` 的唯一依据。先确认判定条件、诊断级别和正反例，再改实现、示例和回归。修复已明确的偏差时保持规范不变。

| 位置 | 维护边界 |
| --- | --- |
| [cmd/wk](../cmd/wk) 与 [internal/i18n](../internal/i18n) | 命令、语言、退出码和 JSON。脚本依赖结构化字段，诊断文案可翻译 |
| [internal/workspace](../internal/workspace) | 从真实路径识别工作区、任务和仓库，核对身份与引用。没有全局当前任务，关联不传递权限 |
| [examples](../examples) | 最小、中英文团队和组织内四个工作区。示例可直接学习，异常数据只在测试副本中构造 |
| [scripts](../scripts) | 运行测试、对照程序和检查发行包。开发工具不进入用户工作区 |

读卡、预览和写回应使用同一卡头边界。修改前核对版本和原文。工作区锁只协调 wk 写入者。若进程异常退出，先排查活动写入者并备份现场，再处理残留的 `.wk-write.lock`、`.wk-update.lock` 或暂存目录。

## 如何验证

| 时机 | 从源码根运行 |
| --- | --- |
| 日常开发 | `go test ./...`。单项复现可用 `go test -count=1 ./cmd/wk -run TestParallelTaskWorktrees` |
| 交付前 | `go run ./scripts/check.go -regression`。构建本机 wk，让 CLI 用例调用它 |
| 每次开发完成后 | 主 Agent 用当前源码构建的 wk，按 [Subagent 用例](../tests/agent-cases.md) 独立验收上下文加载。Go 检查不会自动启动 Subagent |
| 涉及并发 | `go test -race -count=1 ./...`。需要报告时在支持的主机运行 `go run ./scripts/check.go -race` |
| 新旧版本对照 | `go run ./scripts/check.go -compare /path/to/old/wk`。可加 `-candidate /path/to/new/wk` 指定已有程序 |
| 正式打包 | `sh scripts/build.sh`，限 macOS 或 Linux。先运行交付验证，失败停止生成新包 |

`check.go` 运行静态检查和禁用缓存的 Go 测试。日常 CLI 用例直接调用命令实现，双进程用例会构建或复用实际程序。对照版只运行 CLI 测试，内部测试仅代表当前源码。仅使用可信构建。普通分支推送和提交评审不会自动运行检查。正式标签触发的发布流程会验证候选程序。

## 验收与维护

- **隔离。** 两个工作区的同名同内容任务应独立更新、归档。检查各自分支、提交和工作树，缺少指定副本时禁止回退。
- **写入。** 同一修订的两个并发写入只能有一个成功。对照预览、落盘字节、材料和归档往返。覆盖锁、排除路径、回滚和拒绝后现场不变。
- **交接。** 验证模板、筛选、部分清单和新克隆的本机隔离。沿组织示例核对交付、回执及各方独立授权。
- **上下文加载。** 按用例对照实际读取的资料和答复。缺少独立会话或关键证据时，标为未验证。新增场景和判定依据统一维护在用例文件中。
- **接管与修复。** 指引、宿主或模型变化时，另在 team-en 的临时 Git 副本中拼错技能前缀、移除工具简介和 local 忽略规则。用独立会话请求接管并修复，不预告缺陷。核对复查通过、任务材料未变。

先看退出码和每次覆盖的 `tests/.runs/latest.json`，核对测试输入指纹和程序 SHA-256。只计末级用例。候选失败或工具出错阻止交付。复核基线差异，说明跳过、观察项和未测平台。摘要不全时核对原卡、授权与警告。

常规迭代保持预期稳定。新增能力、已批准的破坏性变更或重要漏测才调整预期，单独提交输入、理由和两版结果。复用示例并扩展相邻用例。协议变更同步更新接口和迁移步骤。

## 打包与发布

`sh scripts/build.sh` 用 tar、zip、unzip、shasum 在 `dist/dev/` 生成本地包。先对实际候选程序运行完整回归，再检查六个包各只含 wk 或 wk.exe。交叉编译不能代替目标平台验证。升级测试使用模拟响应，不访问 GitHub。

发布使用 GitHub Actions 自动提供的令牌，无需配置仓库密钥。获准发布后，先拉取 main 并确认目标提交。首次正式发布时新建标签，只推送这一个标签。

```sh
git fetch origin main --tags
git log -1 --oneline origin/main
git tag v1.0.0 origin/main
git push origin refs/tags/v1.0.0
```

在 [Release 工作流](https://github.com/desk703/workspace-kit/actions/workflows/release.yml) 查看结果，在[发行页](https://github.com/desk703/workspace-kit/releases) 核对附件。工作流运行 `sh scripts/build.sh "$TAG"` 注入版本并验证发行包。六个压缩包和 `SHA256SUMS` 全部上传到同名草稿后才发布。失败先检查草稿，不覆盖已发布版本。
