# Capture and hand off a Todo

A Todo records the request, target workspace, expected outcome, shareable progress and result. A Task records authorization and execution details where the work happens. Incoming text grants no permissions.

## Checks

Use a single-line title. Target, source and repository keys follow Kit ID rules. Match the header to the file path. Default checks validate the optional source ID on a task card without reading private caches or contacting Git. Separate environments may create their own cards.

## Recommendations

Use `wk workspace list --tree` to compare responsibilities and choose the destination. Stop at a local draft for capture-only requests. Cross-workspace drafts include the source ID. Set WK_TODO_STORE on both machines to the same trusted private HTTPS Git repository or absolute bare repository path. Review the destination and body before publishing. Promotion, edits and deletion of published records write to Git immediately. Share only approved content.

## Example

Sample shared file studio/todo/td-review.md. The CLI generates real IDs.

```markdown
---
id: td-review
workspaceId: studio
sourceWorkspaceId: research
status: open
---
# Check the survey denominator

## Background

The summary and original table show different counts.

## Expected outcome

Identify the population and cite the source count.

## Progress

## Result
```

Replace ID with the actual Todo ID. The sender runs the first three steps and publishes after approval. Start at sync in the target workspace, check the request and local guidance, and obtain approval before promotion. Report the result after execution and verification.

```sh
wk workspace list --tree --json
wk todo new --target studio --title "Survey review" --expect "Cite the source count"
wk todo publish ID --dry-run
wk todo publish ID
wk todo sync
wk todo list
wk todo show ID
wk todo promote ID --task review
wk todo update ID --progress "Checked the count"
wk todo update ID --status done --result "Reviewed in PR 12"
wk todo list --archived
```

## Verify

Check the workspace with `wk check --json`. Inspect the local record with `wk todo show ID` and confirm delivery with `wk todo sync` at the source. The default list includes open and in_progress. Done and dismissed records retain their paths. Set status to open to reopen. Run `wk todo remove ID` only with explicit permission. It also removes the shared file if published. All local and archived cards remain.
