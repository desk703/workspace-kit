# 创建和交接一次工作

任务卡记录具体目标、范围、授权和进度。只咨询建卡方法时，预览模板即可，避免打开无关任务。接手已有工作时先运行 wk 并读 TASK.md 原卡。仅在明确获准后新建任务或子任务。

## 检查规则

工作区规范要求任务 ID 在 task/ 和 archive/ 之间唯一。缺少普通文件 AGENTS.md 或 TASK.md、卡头缺少标题、有效状态或类型、引用无效都会报错。归档任务只读。

## 建议

先用 `wk task templates` 选模板，用 `wk task templates general` 看初始内容。确认获准后才用 `wk task new review --kind general` 建卡。把决定、证据和下一步写回原卡。授权不清时先确认，避免从父任务推定权限。

## 示例

在 task/review/TASK.md 记录本次审阅。

```markdown
# 核对稿件数字

- 当前状态：进行中
- 类型：general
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
