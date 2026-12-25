# 切换到 2.0

[English](changes.md) · [首页](../README.zh-CN.md)

使用独立目录和程序。验证完成前保留原检出、未跟踪及被忽略的材料和原程序。v2 不读取 v1 布局，也不就地改写旧工程。

1. 在空目录执行 `wk workspace init`，核对两个入口文件。只带入信任的检查项，使用 description 和 command 参数数组。用 `wk repo add` 重新登记直属仓库，本机路径放到 workspace-kit.local.json。其他工作区显式关联。
2. 将方法、工具、知识按职责放入 skills/、tools/、context/ 或 domains/。模板整理成 templates/task/KIND/TASK.md。复制前检查是否包含私人材料。
3. 已授权迁移的任务采用全局唯一的平铺 ID，父子目录改为 Parent 引用。按原卡恢复实际状态、范围、证据、本轮工作和引用。通过原有 Git 流程准备独立工作副本，勿手工搬动 .git 文件。
4. 将 prime、inspect、task prime 的调用换成 `wk`、`wk task show --handoff` 和明确的列表查询。原 skill、workflow 命令改为直接使用文件和指南。客户端核对 JSON v2。执行 `wk check` 并从两个入口试做交接。
5. 回退时先停止写入，切回原程序与原目录。切换后新增的工作需要单独核对和转移，仅降级二进制无法转换工作区。

## 提交前选定任务共享策略

初始化只创建 README.md、AGENTS.md、workspace-kit.json 和 context/，不代改工作区的忽略规则。先在独立检出评估以下示例。注意更深层的忽略规则和全局排除项。

**策略一，任务与历史只留在本机。** 共享工作区指南和知识即可。

```gitignore
/workspace-kit.local.json
/repos/
/task/
/archive/
```

**策略二，团队共享任务卡。** 去掉会排除整棵 `task/` 的旧规则。只共享已审阅的文件，单独排除工作副本和私人材料。下面的例子也允许共享经审阅的归档卡。

```gitignore
/workspace-kit.local.json
/repos/
/task/*/repos/
/task/*/local/
/archive/*/repos/
/archive/*/local/
```

如果归档只留在本机，改用 `/archive/` 忽略整棵目录。共享的子卡仍引用已归档父卡时，其他机器也需要能找到该父卡。先核对任务关系再选择归档策略。两种策略都要审阅卡片内容，私有正文不会因为目录被忽略就从任务卡消失。

- 用 `git check-ignore -v --no-index task/demo/TASK.md task/demo/AGENTS.md task/demo/local/sample` 检查规则。共享任务每张都要同时提交 AGENTS.md 和 TASK.md，在干净检出中执行 `wk check` 验证。Git 不保存空目录，给 `context/` 提交一份有用的背景文档，或在检出后重建目录。
- 用 `git ls-files` 和 `git status --ignored --short` 分别核对跟踪与忽略状态。新增规则不会取消既有跟踪或清除历史。已有敏感内容先按团队流程处理，Kit 不自动改动索引。

## 脚本切换对照

| 原入口 | v2 入口及边界 |
| --- | --- |
| `wk prime` | 在原工作位置执行 `wk --json`。根目录不选当前任务 |
| `wk inspect` | `wk --json` 看入口，按需显式调用 `wk task list --json`、`wk workspace list --json`、`wk repo list --json`。结构验收单独执行 `wk check --json` |
| `wk task prime ID` | `wk task show ID --handoff --json` 看摘要，去掉 `--handoff` 读原卡 |
| `wk workflow`、`wk skill` | 读当前指南和相关 Skill，`wk task templates` 查看起点。`wk check list --json` 只列专业检查，审阅后用 `wk check run NAME` 执行 |
| `tasksDir` | 固定为 `task/`，移除旧配置项。按返回的 `task.path` 或列表元素的 `path` 定位，归档用 `--archived` |

按[客户端契约](client.zh-CN.md)先校验进程退出码、信封 `schemaVersion == 2` 和预期 `workspaceId`，再读取 `result`。不要按显示名称或绝对路径判断工作区身份。版本查询不依赖工作区。

- 列表成功也可能有 `incomplete: true`。显示信封的 `warnings`、`validCount` 和 `invalidCount`，计数基于筛选前的可见范围。受保护项不计数。缺少完整清单时停止批量写入。`wk check` 单独验证可见结构，错误时保留标准输出里的 findings，不能据此推断受保护范围已检查。
- 共享与本机 `exclude` 取并集，只约束 Kit 的发现、访问和移动。宿主、Git 和外部检查另有权限边界。
- `unverified` 仅定位，`unavailable` 停止使用。`wk repo status --json` 显式核验后按仓库检查 `clean` 或 `modified`、分支与提交。`wk check --git` 可让不可用的检出导致非零退出。任何状态都不授予写权限。

并行试用时用两个明确的程序路径和两份独立目录。脚本先在副本验证上述契约，切换或回退时一起更换程序和目录，避免 PATH 选错版本。
