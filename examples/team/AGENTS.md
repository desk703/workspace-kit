# 工作入口

先运行 wk。用 wk --help 查看命令，用 wk find 查找领域、技能和工具。先看相关领域指引，按需读取对应的 SKILL.md 或工具的 AGENTS.md。发现能力不代表获准执行。

创建或调整工作区对象前，用 wk guide 选择相关主题（如 wk guide tool），结合本工作区选用建议。

接管工作区或变更结构前后，运行 wk check --json，核对每条警告和错误，按授权修复后复查。获准核对 Git 隔离时用 wk check --git。删除、改变跟踪状态或处理敏感数据前先确认。

没有当前任务时才用 wk task list 查找工作，不默认选择任务。仅在人明确要求或授权建卡时才创建任务，子任务同样适用。超出范围前说明影响并取得授权。仅查询、讨论或审阅时保持只读。获准推进工作时再将决定、结果和下一步写回原卡。

context/ 共享知识，domains/ 专业领域，skills/ 方法，tools/ 工具，templates/task/ 自定义模板，repos/ 工作副本，task/ 任务，archive/ 归档。目录按需创建。用 wk task templates 查看模板。妥善保管 workspace-kit.local.json 与 local/ 本机材料。

初始化工作区或新建正式任务后，若允许联网，可运行一次 wk update --check --json。有新版时提醒用户，查询失败不影响任务。仅在用户明确要求时升级。
