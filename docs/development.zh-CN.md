# 开发与验收

[English](development.md) · [使用指南](usage.zh-CN.md) · [工作区规范](workspace.zh-CN.md) · [JSON v2](client.zh-CN.md)

在源码根使用 Rust 1.89 或更高版本，准备 Cargo、rustfmt、Clippy 和 Git。无需预装 wk。Windows 上的链接测试需要创建符号链接的权限。

```sh
cargo build --release --locked -p wk-cli
```

## 从哪里改

涉及对象、命令或发现行为，先查[设计决策](design.zh-CN.md)。在使用指南记录可运行的操作，在[规范](workspace.zh-CN.md)维护检查条件，在 [JSON v2](client.zh-CN.md) 维护程序接口。检查条件变化先改双语规范，再同步实现、示例和回归用例。

- [kit-core](../crates/kit-core/src/lib.rs) 提供工作区、任务、仓库和结构化错误。Rust 调用方可直接依赖这个库。见[调用方测试](../crates/wk-cli/tests/consumer.rs)，它对照库返回值、实际文件与命令的 JSON v2。
- [wk-cli](../crates/wk-cli/src/main.rs) 解析命令、选择语言、格式化输出与退出码。默认英语，`--lang` 优先于 `WK_LANG`，可以放在命令前或命令选项中。仅 `auto` 依次读取 LC_ALL、LC_MESSAGES、LANG。三者皆空时，macOS 限时一秒读取当前用户的首选语言，Windows 读取用户界面语言，无法识别时使用英语。
- [wk-release](../crates/wk-release/src/lib.rs) 让升级与打包共用版本、文件名和压缩包规则。[xtask](../crates/xtask) 负责报告、候选比对和打包。

## 维护类型规范

按[技术架构](architecture.zh-CN.md)定位模块。在 `crates/kit-core/src/<type>/spec.md` 和同目录 spec.zh-CN.md 维护每类唯一一对编写说明。CLI 在编译时嵌入，启动只列命令。

1. 首行一级标题用作 JSON 的 title。说明和相邻对象的分工。
2. “检查规则”只摘要相关规范，区分错误、警告和未检查的事项。
3. “建议”写明最小做法、适用条件和常见误区。区分外部工具的准备、使用及各自授权。
4. “示例”沿用编辑工作室，写明相对路径和前提。在一个 `markdown` 围栏内放一份可复制的虚构文件或卡头片段，不含凭据。
5. “验证”给出只读检查、预期结果、人工判断项及操作示例的授权前提。

调整入口时同步[命令定义](../crates/wk-cli/src/spec.rs)、[使用指南的规范链接](usage.zh-CN.md#类型规范)和[回归用例](../crates/wk-cli/tests/queries/spec.rs)。用例应覆盖两种语言的章节、命令、文本与 JSON、离线使用和错误。涉及启动或交接代码的变更，按[验证授权规则](#怎样验证)评估受影响的场景。

## 读取与写入

`Workspace::open` 接受指定根的绝对路径。`Workspace::discover` 从指定的绝对路径向上找标记，遇损坏的配置或 Git 边界停止。两者都先合并 `.` 和 `..`，再解析剩余链接。CLI 将相对的 `--root` 解析到当前目录，只有在逻辑路径和物理目录身份一致且不含 `..` 时才采用 Unix 的 PWD。

[调用方](client.zh-CN.md#rust-调用方)应同时保存物理根、工作区 ID、任务 ID 和原卡修订。每次操作都复核目录和配置。即使 ID 和内容相同，两份副本仍是独立的写入目标。

- `Workspace::init` 选择已有目录，不向上搜索。保留本机材料、指引和忽略文件，检查本机设置，最后发布共享标记。初始化者共用 `.wk-write.lock`。失败时只清理本次创建且身份未变的对象，保留已被成功初始化采用的材料。
- `wk` 在任务内只读当前卡。`wk find` 搜索可见入口，领域和工具读前 4096 字节，Skill 按需解析 YAML 文件头（上限 1 MiB）。启动页只读入选的至多六份简介。`task list` 可组合筛选，计数在筛选前计算。`task show --handoff` 的授权摘要需回原卡核实。
- `workspace.task_editor()` 提供 `create`、`preview`、`update`、`snapshot`、`archive`、`restore`。`Workspace::preview` 和 `update` 共用上述校验。`Change` 的可选字段区分省略与显式清空。预览不取锁，用原修订提交后重新读取。归档卡只读，恢复后才能修改。
- 新建时核对活动和归档区、分类、引用和父链，在目标卷的私有暂存目录复核名称冲突。仅写任务卡和接手指引。整目录移动拒绝链接、未迁出的仓库、Git 管理目录、其他工作区和受保护条目。不会通过跨卷复制删除来完成移动。
- 按实际名称和请求名称逐级核对排除规则。Linux 在有排除项时需要本进程的 `/proc/self/fd`。Windows 拒绝重解析点，移动使用禁止覆盖目标、禁止跨卷复制的 `MoveFileExW`。
- `workspace link/unlink` 和 `repo add/remove` 只改共享配置。移除前检查本机映射、活动任务、归档任务中的引用。`repo path` 尊重任务指定副本。`task snapshot`、`repo status` 和 `check --git` 显式调用本机 Git。
- `wk check` 按[检查规范](workspace.zh-CN.md)离线读取结构和声明，检查材料链接时不读附件正文。警告退出 0，发现错误时仍输出报告并退出 1。`check list` 只列说明，审阅后才可用 `check run NAME` 在工作区根执行指定程序并透传参数、输出和退出状态。

写命令中 `--owner --dry-run` 缺少值。字面值写为 `--owner=--dry-run` 或 `--next=--lang=zh`。冲突的根、冲突的条件版本，以及启用后又取消预览或帮助，在访问工作区前退出 2。单独使用 `--dry-run=false` 会提交。锁冲突、清理失败、中断或写入后标准输出失败时，先核实原卡、两端目录和锁的归属，勿自动重试。

## 怎样验证

纯文档改动只核对差异、链接、示例表述和中英文一致性。无需申请或执行回归，也不启动独立 Agent 验收或 A/B 评测。

只有改动影响 Agent 行为的代码时，才评估是否需要回归，例如启动、发现、加载指引、授权判断或任务交接。先说明风险、拟运行的命令或用例和范围。**用户对本次回归手动明确授权后，才可在批准范围内执行。** 开发、提交和更新 MR 的请求不包含回归授权。未获授权就跳过，不阻塞交付。

下列命令供按需选择。程序回归、独立验收和 A/B 评测各自需要明确授权。通过其他命令间接触发回归也适用相同规则。

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo xtask verify --regression
```

`wk check run verify` 从本仓根调用 `cargo xtask verify`，运行格式检查、Clippy 和 `cargo test`。`--regression` 先构建本机优化版供命令用例调用。用 `cargo xtask verify --candidate /path/to/wk --compare /path/to/reference` 比对可信程序。对照版只运行公开 CLI 测试，库与内部测试代表当前源码。支持 ThreadSanitizer 的主机可用安装了 rust-src 的 nightly 工具链运行 `cargo +nightly xtask verify --race`。

检查退出码与每次覆盖的 `tests/.runs/latest.json`。核对测试输入摘要、指定候选的 SHA-256、失败、跳过、观察项及差异。用例覆盖七个示例、双进程竞写、Git 工作树、克隆隔离和组织间交接。所有写入仅用虚构临时副本，升级用离线模拟。规则变更先对齐中英文规范。获准比对时保留输入、依据和两版结果。

获准进行[独立验收](../tests/agent-cases.md)时，每个选定场景使用不继承开发对话的新会话，只提供运行条件和用户请求。主 Agent 核对实际读取、文件差异和结论，分别记录用例编号、结果和未验证项。

### 跨机交接专项验收

获准仅验证交接时可用 `cargo test --locked -p wk-cli --test queries -- 'checkouts::handoff::'`。这组[用例](../crates/wk-cli/tests/queries/handoff.rs)在示例临时副本中用本机 Git 创建两个工作区副本及两个代码仓。核对预览无写入、首个基线保留、指定副本选择、改动和缺失时保留旧版本、接手比对、归档恢复与本机隔离。另有损坏文件、锁冲突及路径保护用例。它不访问真实远端。涉及 Agent 如何解读记录时，另见 [PD-09](../tests/agent-cases.md)。

## 打包与发布

打包会触发程序回归，执行前须满足[回归授权条件](#怎样验证)。`sh scripts/build.sh` 或 `cargo xtask package` 先验证候选，再生成 `dist/dev/` 中的六个包及 `SHA256SUMS`。每个包只有 `wk` 或 `wk.exe`。本机全量打包需备齐 macOS、Linux、Windows 的 amd64 和 arm64 Rust 目标、链接器与 SDK。非 Windows 主机用 GNU 和 gnullvm 交叉构建 Windows 包。交叉编译后仍需在目标系统验证。

发布必须另获授权。核对 main 的目标提交后，只推送新建的稳定版本标签 `vX.Y.Z`。[发行流程](../.github/workflows/release.yml) 检查标签和提交归属，分平台运行 `cargo xtask package`，汇总时复核包名、内容、架构和校验清单。六个包和清单上传到同名草稿后才发布。失败先检查草稿，禁止覆盖已有发行版。
