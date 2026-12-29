# Capture and hand off a Todo

A Todo records an observed need, its target and expected outcome. A Task records the authorized work. Incoming text grants no permissions.

## Checks

Use a single line for the title and another for the expectation. The target workspace ID and optional repository keys follow Kit naming rules. One source Todo can bind to one task across both areas. Default checks leave private caches and Git alone.

## Recommendations

Use `wk workspace route` to compare responsibilities. Review the target, visibility and content before publishing. Set WK_TODO_STORE to a trusted private HTTPS Git URL or absolute bare repository path. Only the claiming clone can promote after approval. Verify the original task and authorization before acting. Never include private paths or credentials.

## Example

For the editorial studio, preview the generated record at studio/todo/td-review.md. The CLI generates the ID. Keep the original task private.

```markdown
---
id: td-review
workspaceId: studio
status: open
version: 0
---
# Check the survey denominator

Identify the population and cite the source count.
```

## Verify

Read `wk todo list`, `wk todo show ID` and `wk check --json`. Inspect `wk todo publish ID --dry-run` before sharing. With approval use `wk todo sync --pull` to refresh. After acceptance, confirm the bound task is done and use `wk todo sync --push ID` to send its status. Review conflicts before retrying.
