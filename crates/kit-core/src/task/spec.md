# Create and hand off a task

The card records this goal, scope, authorization and progress. Keep advice read-only and unrelated tasks closed. Run wk and confirm the original TASK.md at handoff. Obtain explicit permission to create a task or child.

## Checks

IDs and Kind match `^[a-z0-9][a-z0-9_-]{0,79}$`. The workspace specification requires unique IDs across task/ and archive/. Missing regular AGENTS.md or TASK.md files, a missing title, invalid or absent status or kind, and invalid references are errors. Archived tasks are read-only. Check the format, repository keys and identities of optional versions.json against the specification, card and registry.

## Recommendations

With approval, use `wk todo promote` to create a local task with a source ID. The request grants no execution authority. Review `wk todo show ID` and record the local result with `wk todo update ID`. Removing the source leaves the task intact.

With permission use `wk task new review --kind prd`. The default classification is general. No registration is needed. Filter with `wk task list --kind prd`. All kinds start with a planned TASK.md and AGENTS.md and grant no execution authority. Declare the parent only on the child, without cycles or inherited permission. Use existing primary and related domains. Include task copies in the registered repositories on the card. Record the goal, scope, authorization, progress, evidence and next step.

Keep knowledge in Context or Domain. Choose Skills and Tools explicitly. Write authorized local steps in the task AGENTS.md. Create docs/, test/ and output/ as needed. Keep local/ material and repos/ checkouts off Git. Extra instructions, attachments and directories from older setups are no longer generated. Move checkouts out and release copy requirements before using archive or restore.

For tasks with code, preview with `wk task snapshot review --dry-run` and record clean commits with `wk task snapshot review` when authorized. The first snapshot sets each baseline. Verify remote availability and share the reviewed version record, card, guide and text through Git. Keep attachments and databases in local/. Check both old and new paths when archiving or restoring. At handoff, use `wk repo status --task review` with permission to compare actual revisions. Preserve local edits.

## Example

After authorization to begin work, record progress in task/review/TASK.md.

```markdown
# Check the numbers

- Status: active
- Kind: prd
- Next: Confirm the denominator

## Goal
Verify the survey percentage in chapter two.

## Scope and authorization
Check sources only. Publication requires approval.

## Current work
Located the survey. The response count still needs verification.
```

## Verify

Compare `wk task show review --handoff` with the original card and review `wk check --json`. Preview updates with `--dry-run`, submit the original revision with `--if-match` and reread after writing.
