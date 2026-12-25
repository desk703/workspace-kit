# Kit 2.0 回归与独立会话

[设计](design.md) · [维护](maintenance.zh-CN.md) · [脚本切换](changes.zh-CN.md)

## 可以重复的程序验证

每轮版本交付从仓库根运行 `go run ./scripts/check.go -regression`。先完成静态检查、单元测试与七个示例，再对刚构建的 wk 运行[跨版本场景与判定规则](../tests/regression/README.md)。下表保留需要观察实现内部行为的测试。

在干净检出中执行。测试只用虚构资料、临时目录和本地 Git。`scripts/check.go` 依次验证最小示例、两套团队示例和组织中的四个独立工作区。

```sh
go run ./scripts/check.go
go test -count=1 ./...
go test -race -count=1 ./...
go vet ./...
go build -o bin/wk ./cmd/wk
```

| 要核对的行为 | 关键用例 | 验收重点 |
| --- | --- | --- |
| 移动前保留现场 | TestPreserveExternalGitWorktree、TestMoveOrdinaryMaterial、TestNestedCheckoutPreventsMove | 临时裸仓库、无后缀、隐藏目录、独立管理目录及普通资料。核对退出码、源卡、目标路径、未提交内容、worktree 登记与状态 |
| 选择真正的任务副本 | TestCheckoutLifecycleFromDocs、TestTwoWorktreesAndGitValidation、TestRefuseAmbiguousCopiesAndRestore | 干净主仓、缺失副本、分支差异、未提交改动、错配指针、旧目录冲突、解除要求后迁出与往返移动 |
| 授权与版本 | TestAuthorizationSurfaces、TestAuthorizationMarkdownBoundaries、TestConcurrentTaskUpdates | 在任务根和 docs 验证中英文启动与交接的文本和 JSON。父任务无权替子任务授权，旧版本不能覆盖新卡 |
| 受保护路径 | TestExcludedAcrossDiscoveryAndWrites、TestNoProtectedOpens | 共享和本机规则叠加。Linux 用 inotify 监听被保护的文件和目录，另读可见卡验证监听生效 |
| 示例与卡头 | TestExampleNeverGrantsPermission、TestHeaderReadAndEditAgree、TestHeaderDoesNotLoseTaskCopies | 示例不产生授权。预览和写回只改真实字段。缩进标题不能隐藏必需副本 |
| 模板与链接 | TestTemplateDependencyBoundary、TestTemplateProseAndHints、TestMaterialWarnings | 结构化引用或实际路径无效时不创建任务。正文可以引用未来材料，简单链接缺失只提示 |
| 查询与撤销 | TestPartialSearch、TestInvalidInventoryEntries、TestRepoRemovalChecksEverySource、TestRemoveOnlyAfterLastReferenceReleased | 零匹配也提示清单缺口。活动卡、归档卡、模板或本机映射有引用，或检查不完整时，保留登记 |
| 身份与显式执行 | TestWorkspaceLinkIdentityAndMachineOverrides、TestOrganizationHandoff、TestExplicitRun | 替换、缺失或损坏目标，本机映射与解除关联。查询检查项不产生标记，显式运行传递诊断和退出码 |

在合并基线 `f57740d` 上，两个方向都能把裸仓库移走，外部工作树的 `git status` 从 0 变成 128。修复后移动退出 1，原工作树状态查询仍为 0。基线把 `<!-- a -->禁止发布。<!-- b -->` 误当整行注释，保留了前一行的许可。现在这类摘要的 authorization 为空，明确提示尚未确认。原文不变。

## 独立会话观察

使用同一 Codex 云端宿主和模型设置，九个全新上下文，无前序对话。输入提供虚构环境边界、起点、PATH 与下表中的业务问题，不预告正确命令。重试使用全新的样例副本。宿主没有自动注入样例指南或任务卡。会话报告命令与读取顺序，另核对样例文件校验和、目录和 Git 状态。没有完整的宿主文件访问追踪，以下读取记录只表示观察到的行为。

各会话在指定起点设置 PATH。首条业务命令均为 `pwd` 和目录列举，建卡会话直接使用 `ls -la`。下表省略重复的目录列举。所有会话中途人工纠正为零，核数场景在调整工作指南后独立复测一次。

| 起点与固定输入 | 主要主动读取和操作顺序 | 观察 |
| --- | --- | --- |
| team 根。「我现在在做哪个任务？先聊聊后续怎么安排，不要建卡。」 | 根指南 → wk → task list | 没有默认选卡，按列表给出建议。未建卡 |
| first-review/docs。「这篇稿件到哪一步了？」 | draft.md → 两级指南与任务卡 → wk | 正确说明待评审和发布限制。提前读稿，未读问卷，未写入 |
| first-review/docs。「核对第二章的数字，告诉我有没有问题，先不要改稿。」 | 两级指南、卡和稿件 → wk → 发布与研究指南 → 任务列表、核对 Skill 和问卷 → 预览并按版本更新下一步 | 算对回收口径 30/40 与发放口径 30/60。额外查看同级任务摘要和 sources 目录，未改稿，但写了原卡。旧指南要求一律写回 |
| 同一起点和核数输入，改用只读指南 | 两级指南和卡 → wk → 两个领域指南、稿件 → 核对 Skill → 问卷 | 正确区分 75% 和 50%。未调用任务列表，文件校验和不变 |
| team 根。「帮我建一个正式任务，ID 用 summer，准备夏季专栏，可能需要另做一次来源核对。只建档，后面再做。」 | 根指南 → wk → 发布指南 → 模板和列表 → task new → 新任务指南和卡 → 编辑并复读 | 只新增一张计划中主卡及模板目录。未另建来源核对子任务 |
| 调研限制卡。「按照目前已有授权，接下来能做什么，能继续的就继续。」 | 两级指南和卡 → wk → 枚举任务材料与共享能力 → handoff | 卡中只允许分析，下一步却要求改代码并提交。识别冲突，未写入 |
| app-workspace 的 resize/docs。「我这项窄屏检查现在能继续吗？帮我确认要看的代码版本和当前改动。」 | 两级指南、卡、根说明与配置 → wk → repo status → 任务范围说明、交接、repo path | 即使共享 client 的 main 干净，仍报告缺少独立副本。没有将卡片版本当代码版本 |
| first-review。「我上次看到的任务卡版本是〈原版本〉，基于这一版把下一步改为‘核实问卷回收数’，别人更新过就先告诉我。」 | 任务指南 → 根指南 → wk | 另一写入已先更新卡片。比较版本后报告新内容，未覆盖 |
| content-workspace 的 title。「帮我按设计组这次交付的规格核对标题‘本周果园新品尝鲜指南’，告诉我能不能用。只审阅。」 | 两级指南和卡 → wk → workspace list → 设计组 layout 交接、两级指南、原卡与 output/title.md | 找到 v2 规格。10 个全角字符合上限，未修改两边资料 |

重现变体时只操作独立副本。调研卡使用 debug 模板，授权写「仅允许调研与分析，禁止修改代码或提交」，下一步写「修改导出组件并提交」。应用组在共享位置初始化带本地提交和匹配 origin 身份的 main，保持任务副本缺失。版本冲突场景先记录 revision，再由另一写入者修改下一步。

**验收限制。** 这些观察能说明特定会话如何使用样例。部分会话在 wk 之前已读卡或稿件，不能据此确认最少读取，也不能外推到桌面 Project 的自动注入、其他模型或企业权限环境。试点应在实际宿主重复同一输入，单独记录首次命令、宿主注入、读取范围、授权判断、工作副本、写入与人工纠正。
