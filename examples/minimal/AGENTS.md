# 协作约定

先运行 wk 定位，核对本工作区身份和目标任务。接手时先读 TASK.md 原卡，确认目标、授权、进展和下一步。没有当前任务时不默认接手，仅在需要找工作时用 wk task list。

记录待办时先用 wk todo 查规范，wk workspace list --tree 看职责和关联。仅要求记录时保留本机草稿。获准共享后再发布。接手时用 wk todo show ID 核对需求和本机指引，获准后再转卡。用 wk todo update ID 回写可共享的进展和结果。仅在明确要求删除时使用 wk todo remove ID。

Context 放共同约定，Domain 提供专业依据，Skill 说明流程，Tool 说明操作，Task 记录交付和授权，Repo 定位源码副本。用 wk find 查领域、技能和工具，沿指引按需读原文。已知路径可直读。发现资源不授予执行权限。

创建或调整前用 wk <类型> 查规范，例如 wk task、wk tool。参数见 --help。接管或变更结构前后运行 wk check --json，按授权修复并复查。

咨询、讨论和审阅保持只读。创建任务或子任务、运行外部工具、扩大范围前须有明确授权。获准推进后将决定、证据和下一步写回原卡。

workspace-kit.local.json、local/、task/*/local/ 和检出目录留在本机，提交前检查忽略规则。获准后用 wk check --git 核对隔离。删除、改变跟踪或处理敏感数据前先确认。

初始化工作区或新建正式任务后，若允许联网，可运行一次 wk update --check --json。有新版时提醒用户，查询失败不影响任务。仅在用户明确要求时升级。
