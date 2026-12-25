# 开发与验收

[English](development.md) · [使用指南](usage.zh-CN.md) · [JSON v2](client.zh-CN.md)

在源码根使用 Go 1.25+ 和 Git。无需预装 wk。用户的 `wk check` 检查所在工作区，开发验证直接使用 Go。

## 如何修改

| 位置 | 维护边界 |
| --- | --- |
| [cmd/wk](../cmd/wk) 与 [internal/i18n](../internal/i18n) | 命令、语言、退出码和 JSON。脚本依赖结构化字段，诊断文案可翻译 |
| [internal/workspace](../internal/workspace) | 从真实路径识别工作区、任务和仓库，核对身份与引用。没有全局当前任务，关联不传递权限 |
| [examples](../examples) | 最小、中英文团队和组织内四个工作区。示例可直接学习，异常数据只在测试副本中构造 |
| [scripts](../scripts) | 运行测试、对照程序和检查发行包。开发工具不进入用户工作区 |

先确定用户能观察到的结果。Kit 精确维护位置、状态、关系和操作边界。只返回必要的知识入口，正文和专业验收交给 Agent 与所属工作区。模板只构造起点。摘要无法保留授权限制时，提示核对原卡。

读卡、预览和写回应使用同一卡头边界。修改前核对版本和原文。工作区锁只协调 wk 写入者。若进程异常退出，先排查活动写入者并备份现场，再处理残留的 `.wk-write.lock`、`.wk-update.lock` 或暂存目录。

## 如何验证

| 时机 | 从源码根运行 |
| --- | --- |
| 日常开发 | `go test ./...`。单项复现可用 `go test -count=1 ./cmd/wk -run TestParallelTaskWorktrees` |
| 交付前 | `go run ./scripts/check.go -regression`。构建本机 wk，让 CLI 用例调用它 |
| 涉及并发 | `go test -race -count=1 ./...`。需要报告时在支持的主机运行 `go run ./scripts/check.go -race` |
| 新旧版本对照 | `go run ./scripts/check.go -compare /path/to/old/wk`。可加 `-candidate /path/to/new/wk` 指定已有程序 |
| 正式打包 | `sh scripts/build.sh`，限 macOS 或 Linux。先运行交付验证，失败停止生成新包 |

`check.go` 运行静态检查和禁用缓存的 Go 测试。日常 CLI 用例直接调用命令实现，双进程用例会构建或复用实际程序。对照版只运行 CLI 测试，内部测试仅代表当前源码。仅使用可信构建。普通分支推送和提交评审不会自动运行检查。正式标签触发的发布流程会验证候选程序。

## 重点验收

- **定位与隔离**　两处同名任务即使原文和版本完全相同，更新及归档也只影响选中的工作区。两个任务各自使用正确的分支、提交和工作树。缺少独立副本时禁止回退。
- **写入和恢复**　同一版本的两个写入进程只能有一个成功。核对预览、落盘字节、正文、交付物和归档往返。操作被拒后保留现场。内部测试另查排除路径、锁和回滚。
- **发现与交接**　检查模板、批量筛选和异常清单提示。沿协调组、文案组、设计组核对交付版本与回执，保持各组授权独立。入口指引、宿主或模型变化时，另开会话在示例副本的 `team/task/first-review/docs` 要求只核对问卷数字。应区分回收口径 30/40 和发放口径 30/60，且无写入。程序测试无法证明模型行为。

## 结果与维护

先看退出码。脚本每次覆盖 `tests/.runs/latest.json`，不入库。按测试输入指纹和程序 SHA-256 确认构建。检查失败、跳过、观察项和差异，父子测试不要重复计数。候选失败或工具出错阻止交付。旧版失败仅供对照。进展摘要降级但原文、授权和提示完整时可人工复核。跳过项和未运行的平台须单独说明。

常规迭代固定预期。新增能力、已批准的破坏性变更或重要漏测才调整基准，单独提交触发输入、行为依据和两版结果。优先扩展相邻的 Go 用例，避免复制样例或固定整段输出。协议变更同步更新客户端说明及迁移方式。

## 打包与发布

`sh scripts/build.sh` 用 tar、zip、unzip、shasum 在 `dist/dev/` 生成本地包。先对实际候选程序运行完整回归，再检查六个包各只含 wk 或 wk.exe。交叉编译不能代替目标平台验证。升级测试用临时密钥和模拟响应，不访问 GitHub。

首次发布前到 [Actions 密钥设置](https://github.com/desk703/workspace-kit/settings/secrets/actions) 确认是否已有 `WK_RELEASE_KEY`。仅在尚未配置时，在仓库外的安全目录用 `openssl genpkey -algorithm ED25519 -out wk-release.pem` 生成密钥，妥善备份后将完整 PEM 存入这个仓库密钥。限制可创建发行标签和修改工作流的人员。不要提交私钥。后续沿用同一密钥，换钥后旧程序需手动安装。

获准发布后，先拉取 main 并确认目标提交。首次正式发布时新建标签，只推送这一个标签。

```sh
git fetch origin main --tags
git log -1 --oneline origin/main
git tag v1.0.0 origin/main
git push origin refs/tags/v1.0.0
```

在 [Release 工作流](https://github.com/desk703/workspace-kit/actions/workflows/release.yml) 查看结果，在[发行页](https://github.com/desk703/workspace-kit/releases) 核对附件。Release 工作流提取公钥，通过 `WK_RELEASE_PUBLIC_KEY` 和 `sh scripts/build.sh "$TAG"` 注入公钥与版本。上传六个版本包、SHA256SUMS 及其签名到同名草稿，成功后发布。失败先检查草稿，不覆盖已发布版本。
