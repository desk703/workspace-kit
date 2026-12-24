# 切换到 2.0

[English](changes.md) · [首页](../README.zh-CN.md)

使用独立目录和程序。验证完成前保留原检出、未跟踪及被忽略的材料和原程序。v2 不读取 v1 布局，也不就地改写旧工程。

1. 在空目录执行 `wk workspace init`，核对两个入口文件。只带入信任的检查项，使用 description 和 command 参数数组。用 `wk repo add` 重新登记直属仓库，本机路径放到 workspace-kit.local.json。其他工作区显式关联。
2. 将方法、工具、知识按职责放入 skills/、tools/、context/ 或 domains/。模板整理成 templates/task/KIND/TASK.md。复制前检查是否包含私人材料。
3. 已授权迁移的任务采用全局唯一的平铺 ID，父子目录改为 Parent 引用。按原卡恢复实际状态、范围、证据、本轮工作和引用。通过原有 Git 流程准备独立工作副本，勿手工搬动 .git 文件。
4. 将 prime、inspect、task prime 的调用换成 `wk`、`wk task show --handoff` 和明确的列表查询。原 skill、workflow 命令改为直接使用文件和指南。客户端核对 JSON v2。执行 `wk check` 并从两个入口试做交接。
5. 回退时先停止写入，切回原程序与原目录。切换后新增的工作需要单独核对和转移，仅降级二进制无法转换工作区。
