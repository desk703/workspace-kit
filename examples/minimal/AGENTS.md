# 协作约定

先运行 wk 定位，核对本工作区身份和目标任务。接手时先读 TASK.md 原卡，确认目标、授权、进展和下一步。没有当前任务时不默认接手，仅在需要找工作时用 wk task list。

用 wk todo 查待办规范。每条待办保存在当前工作区的 todo/<id>.md。只要求记录时写到这里即可。用 wk todo show ID 核对原文，明确获准后再转为任务。用 wk todo update ID 记录进展和结果。仅在明确要求删除时使用 wk todo remove ID。是否分享、分享给谁和如何传递由用户另行决定。

Context 放共同约定，Domain 提供专业依据，Skill 说明流程，Tool 说明操作，Task 记录交付和授权，Repo 定位源码副本。用 wk find 查领域、技能和工具，沿指引按需读原文。已知路径可直读。发现资源不授予执行权限。

创建或调整前用 wk <类型> 查规范，例如 wk task、wk tool。参数见 --help。接管或变更结构前后运行 wk check --json，按授权修复并复查。

咨询、讨论和审阅保持只读。创建任务或子任务、运行外部工具、扩大范围前须有明确授权。获准推进后将决定、证据和下一步写回原卡。

通过 Git 共享活动或归档任务前先审阅文件。二进制附件和私人输入留在 local/，工作副本留在 repos/。获准后用 wk task snapshot ID 记录无本机改动的仓库版本。接手时用 wk task show ID --handoff 对照原卡，获准后用 wk repo status --task ID 比对。保留本机修改，另行核实远端能否取到提交。

workspace-kit.local.json 留在本机。获准后用 wk check --git 核对隔离。删除、改变跟踪或处理敏感数据前先确认。

初始化工作区或新建正式任务后，若允许联网，可运行一次 wk update --check --json。有新版时提醒用户，查询失败不影响任务。仅在用户明确要求时升级。
