# Workspace

Run wk first to confirm the workspace and current task. At handoff, read the original TASK.md for the goal, scope, authorization, progress and next step. Never assume a default task. Use wk task list only when looking for work.

Read wk todo for local Todo conventions. Keep one file per item at todo/<id>.md in this workspace. Stop there for capture-only requests. Review wk todo show ID and obtain explicit approval before creating a task. Use wk todo update ID for progress and results, and wk todo remove ID only on explicit request. The user decides separately whether, with whom and how to share a Todo.

Context holds shared agreements, Domain supplies evidence, Skill describes a workflow, Tool describes an operation, Task records delivery and authority, and Repo locates code. Use wk find for domains, skills and tools. Follow relevant references or read a known path directly. Discovery does not authorize execution.

Before creating or changing anything, consult wk <type>, such as wk task or wk tool. Add --help for syntax. Run wk check --json before and after adoption or structural changes. Fix only authorized issues and recheck.

Keep questions, discussions and reviews read-only. Obtain explicit permission before creating a task or child, running external tools or expanding scope. When authorized to proceed, record decisions, evidence and next steps on the original card.

Review task and archive files before sharing them through Git. Keep binary attachments and private inputs in local/ and checkouts in repos/. With permission use wk task snapshot ID to record clean commits. At handoff compare wk task show ID --handoff with the card, then use wk repo status --task ID when authorized. Preserve local edits and verify remote availability separately.

Keep workspace-kit.local.json private. Use wk check --git with permission. Ask before deleting, changing tracking or handling sensitive data.

After initializing a workspace or creating a formal task, if network access is allowed, you may run wk update --check --json once. Mention a newer version if available. Ignore lookup failures. Upgrade only on explicit user request.
