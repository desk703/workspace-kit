# 开发与验收

[English](development.md) · [使用指南](usage.zh-CN.md) · [工作区规范](workspace.zh-CN.md) · [JSON v2](client.zh-CN.md)

在源码根使用 Rust 1.89 或更高版本，准备 Cargo、rustfmt、Clippy 和 Git。无需预装 wk。Windows 上的链接测试需要创建符号链接的权限。

```sh
cargo test --workspace --locked
cargo build --release --locked -p wk-cli
```

## 从哪里改

- [kit-core](../crates/kit-core/src/lib.rs) 提供工作区、任务、仓库和结构化错误。Rust 调用方可直接依赖这个库。见[调用方测试](../crates/wk-cli/tests/consumer.rs)，它对照库返回值、实际文件与命令的 JSON v2。
- [wk-cli](../crates/wk-cli/src/main.rs) 解析命令、选择语言、格式化输出与退出码。默认英语，`--lang` 优先于 `WK_LANG`，可以放在命令前或命令选项中。仅 `auto` 依次读取 LC_ALL、LC_MESSAGES、LANG。三者皆空时，macOS 限时一秒读取当前用户的首选语言，Windows 读取用户界面语言，无法识别时使用英语。
- [wk-release](../crates/wk-release/src/lib.rs) 让升级与打包共用版本、文件名和压缩包规则。[xtask](../crates/xtask) 负责报告、候选比对和打包。日常回归直接运行 Cargo 测试。

## 维护内置指引

按[指引编写标准](guide.zh-CN.md)同步维护双语主题、示例和验证方式。进入工作区前即可运行 `wk guide`。CLI 直接嵌入 Markdown，启动页只列命令。变更推荐做法无需新增检查。改动共用启动指引时，除程序回归外还须运行全套[独立验收](../tests/agent-cases.md)。

## 读取与写入

`Workspace::open` 接受指定根的绝对路径。`Workspace::discover` 从指定的绝对路径向上找标记，遇损坏的配置或 Git 边界停止。两者都先合并 `.` 和 `..`，再解析剩余链接。CLI 将相对的 `--root` 解析到当前目录，只有在逻辑路径和物理目录身份一致且不含 `..` 时才采用 Unix 的 PWD。

调用方同时保存物理根、工作区 ID、任务 ID 和原卡修订。每次操作复核目录和配置。发现路径被移动或替换，或新增更近的工作区或 Git 边界时，应重新发现。相同 ID、相同内容的两份副本仍是独立的写入目标。

- `Workspace::init` 选择已有目录，不向上搜索。保留本机材料、指引和忽略文件，检查本机设置，最后发布共享标记。初始化者共用 `.wk-write.lock`。失败时只清理本次创建且身份未变的对象，保留已被成功初始化采用的材料。
- `wk` 在任务内只读当前卡。`wk find` 搜索可见入口，每份指引最多读开头 4096 字节。启动页只读入选的至多六份简介。`task list` 可组合筛选，计数在筛选前计算。`task show --handoff` 的授权摘要需回原卡核实。
- `workspace.task_editor()` 提供 `create`、`preview`、`update`、`archive`、`restore`。`Workspace::preview` 和 `update` 共用上述校验。`Change` 的可选字段区分省略与显式清空。预览不取锁，用原修订提交后重新读取。归档卡只读，恢复后才能修改。
- 新建时核对活动和归档区、模板、引用和父链，在目标卷的私有暂存目录复核名称冲突。模板根的 `directories.txt` 只作输入，子目录的同名材料占用输出位置。整目录移动拒绝链接、未迁出的仓库、Git 管理目录、其他工作区和受保护条目。不会通过跨卷复制删除来完成移动。
- 按实际名称和请求名称逐级核对排除规则。Linux 在有排除项时需要本进程的 `/proc/self/fd`。Windows 拒绝重解析点，移动使用禁止覆盖目标、禁止跨卷复制的 `MoveFileExW`。
- `workspace link/unlink` 和 `repo add/remove` 只改共享配置。移除前检查本机映射、活动任务、归档任务和模板引用。`repo path` 尊重任务指定副本。只有 `repo status` 和 `check --git` 调用本机 Git。
- `wk check` 按[检查规范](workspace.zh-CN.md)离线读取结构和声明，检查材料链接时不读附件正文。警告退出 0，发现错误时仍输出报告并退出 1。`check list` 只列说明，审阅后才可用 `check run NAME` 在工作区根执行指定程序并透传参数、输出和退出状态。

写命令中 `--owner --dry-run` 缺少值。字面值写为 `--owner=--dry-run` 或 `--next=--lang=zh`。冲突的根、冲突的条件版本，以及启用后又取消预览或帮助，在访问工作区前退出 2。单独使用 `--dry-run=false` 会提交。锁冲突、清理失败、中断或写入后标准输出失败时，先核实原卡、两端目录和锁的归属，勿自动重试。

## 怎样验证

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo xtask verify --regression
```

`wk check run verify` 从本仓根调用 `cargo xtask verify`，运行格式检查、Clippy 和 `cargo test`。`--regression` 先构建本机优化版供命令用例调用。用 `cargo xtask verify --candidate /path/to/wk --compare /path/to/reference` 比对可信程序。对照版只运行公开 CLI 测试，库与内部测试代表当前源码。支持 ThreadSanitizer 的主机可用安装了 rust-src 的 nightly 工具链运行 `cargo +nightly xtask verify --race`。

检查退出码与每次覆盖的 `tests/.runs/latest.json`。核对测试输入摘要、指定候选的 SHA-256、失败、跳过、观察项及差异。用例覆盖七个示例、双进程竞写、Git 工作树、克隆隔离和组织间交接。所有写入仅用虚构临时副本，升级用离线模拟。规则变更先对齐中英文规范，保留输入、依据和两版结果。

每次开发后主 Agent 按[独立验收用例](../tests/agent-cases.md)另做盲测，核对实际读取和结论。缺少独立会话或关键证据应列为未验证。

## 打包与发布

`sh scripts/build.sh` 或 `cargo xtask package` 先验证候选，再生成 `dist/dev/` 中的六个包及 `SHA256SUMS`。每个包只有 `wk` 或 `wk.exe`。本机全量打包需备齐 macOS、Linux、Windows 的 amd64 和 arm64 Rust 目标、链接器与 SDK。非 Windows 主机用 GNU 和 gnullvm 交叉构建 Windows 包。交叉编译后仍需在目标系统验证。

发布必须另获授权。核对 main 的目标提交后，只推送新建的稳定版本标签 `vX.Y.Z`。[发行流程](../.github/workflows/release.yml) 检查标签和提交归属，分平台运行 `cargo xtask package`，汇总时复核包名、内容、架构和校验清单。六个包和清单上传到同名草稿后才发布。失败先检查草稿，禁止覆盖已有发行版。
