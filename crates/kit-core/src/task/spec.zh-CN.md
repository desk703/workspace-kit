# 创建和交接一次工作

任务卡记录本次目标、范围、授权和进展。只咨询时保持只读，无需打开无关任务。接手时先运行 wk 并核对 TASK.md 原卡。新建任务或子任务都须明确授权。

## 检查规则

ID 和 Kind 均匹配 `^[a-z0-9][a-z0-9_-]{0,79}$`。工作区规范要求任务 ID 在 task/ 和 archive/ 之间唯一。缺少普通文件 AGENTS.md 或 TASK.md、卡头缺少标题、有效状态或类型、引用无效都会报错。归档任务只读。可选 versions.json 的格式、仓库键和身份须与规范、原卡和登记一致。

## 建议

获准后用 `wk todo promote` 建立带来源待办 ID 的本机任务，需求原文不授予执行权。用 `wk todo show ID` 核实来源，完成后用 `wk todo update ID` 在本机记录结果。来源已删除不影响任务。

获准后用 `wk task new review --kind prd` 建卡。默认 general，分类无需登记，`wk task list --kind prd` 按分类筛选。统一生成计划中的 TASK.md 与 AGENTS.md，默认无执行权限。只在子卡声明父任务，不能继承权限或形成环。主领域和关联领域须存在，任务副本须列入已登记仓库。写明目标、范围与授权、进展、证据和下一步。

业务知识放 Context 或 Domain，显式选择 Skill 和 Tool。按授权在任务 AGENTS.md 记录局部步骤。按需创建 docs/、test/、output/。个人资料放 local/，独立检出放 repos/，都不提交。旧工作区的额外指引、附件和目录不再自动补充。归档用 archive，恢复用 restore，先迁出副本并解除要求。

跨机接续有代码依赖的任务时，获准后用 `wk task snapshot review --dry-run` 预览，再用 `wk task snapshot review` 记录各仓干净提交。初次记录作为基线。交接时核实远端可获取提交，使用 Git 共享经审阅的版本记录、卡片、指引和文本。附件和数据库留在 local/。归档和恢复时核对原路径移除和新路径加入。接手时获准后用 `wk repo status --task review` 核对实际版本，保留本机改动。

## 示例

获准开始工作后，在 task/review/TASK.md 记录审阅进度。

```markdown
# 核对稿件数字

- 当前状态：进行中
- 类型：prd
- 下一步：核对分母

## 目标
确认第二章引用的问卷比例。

## 范围与授权
只核对来源，未经批准不得发布。

## 本轮工作
已定位问卷，回收数待核对。
```

## 验证

用 `wk task show review --handoff` 对照原卡和 `wk check --json` 的诊断。更新时先用 `--dry-run`，提交时用 `--if-match` 携带原修订，写后重读。
