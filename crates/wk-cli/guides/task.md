# Create and hand off a task

A task card records one goal, scope, authorization and progress. For advice on starting a task, preview the template and leave unrelated cards closed. When taking over existing work, run wk and read the original TASK.md. Create a task or child only with explicit authorization.

## Checks

The workspace specification requires unique IDs across task/ and archive/. Missing regular AGENTS.md or TASK.md files, a missing title, invalid or absent status or kind, and invalid references are errors. Archived tasks are read-only.

## Recommendations

Choose a template with `wk task templates`. Inspect its starting content with `wk task templates general`. Only after approval, create the card with `wk task new review --kind general`. Record decisions, evidence and next steps on the card. Clarify uncertainty and avoid inferring permission from the parent task.

## Example

Record the review in task/review/TASK.md.

```markdown
# Check the numbers

- Status: active
- Kind: general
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
