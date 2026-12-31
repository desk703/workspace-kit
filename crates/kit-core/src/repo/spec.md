# Register a repository and choose a checkout

Repo is a registered external resource. The repositories map in workspace-kit.json maps a key to owner/repo. workspace-kit.local.json can override its local path.

## Checks

Unregistered local mappings or task references are errors. Task Copies must be a subset of Repos. A required copy uses only task/<id>/repos/<name>/. Stop if missing. Declarations can precede checkout. Removal requires complete inspection of active cards, archives and local mappings. Release all references first.

## Recommendations

Inspect registrations with `wk repo list` and locate a checkout with `wk repo path api`. Shared checkouts default to repos/api/. Confirm identity, branch and permissions. With permission use add or remove for registration. Use Git for cloning, worktrees, comparison, commits and pushes. Keep checkouts out of workspace commits.

When the task has versions.json, `wk repo status --task review` reports checkout state and commit comparison separately. Investigate modifications, missing copies, identity problems or different commits. Use the full commit ID. Branches are hints. The command never switches checkouts or verifies remote availability.

## Example

Declare an already registered api in the task/review/TASK.md header. Registration requires permission for `wk repo add api example/api`.

```markdown
- Repos: api
- Task Copies: api
```

## Verify

Start with `wk check --json` for structure. With permission to invoke Git, verify using `wk repo status --task review` or `wk check --git`. Paths and origin suffixes cannot authenticate the server.
