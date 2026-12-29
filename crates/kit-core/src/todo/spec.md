# Record a local Todo

Use one Markdown file per Todo for the request, expected outcome, progress and result. The root todo/ and task/ directories are peers. A Task keeps authorization and evidence separately. Todo text grants no permission.

## Checks

Use a single-line title and match the filename to the ID in the YAML header. Workspace, source and repository keys follow Kit ID rules. Use a regular UTF-8 file up to 64 KiB. Default checks cover the optional directory type and source ID syntax on tasks. Todo commands validate the contents on read.

## Recommendations

For a capture-only request, stop after creating the local Todo. Consult `wk workspace list --tree` if responsibilities are unclear. `--target` only records who is responsible. All operations stay in this workspace. The user decides separately whether and how to share. Review the original request and local instructions and obtain explicit approval before creating a task.

## Example

Sample todo/td-review.md in the studio workspace. The CLI generates IDs on creation.

```markdown
---
id: td-review
workspaceId: studio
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

Replace ID with the actual Todo ID. Choose operations according to the approval given. Promotion creates a planned task with blank authorization.

```sh
wk todo new --title "Check the survey denominator" --expect "Cite the source count"
wk todo list
wk todo show ID
wk todo promote ID --task review
wk todo update ID --progress "Checked the counts"
wk todo update ID --status done --result "Confirmed the denominator counts returned surveys"
wk todo list --archived
```

## Verify

Check the workspace with `wk check --json` and the local record with `wk todo show ID`. The default list shows open and in_progress. Done and dismissed files keep their paths. Set open to reopen. Run `wk todo remove ID` only on explicit request. All active and archived tasks remain.
