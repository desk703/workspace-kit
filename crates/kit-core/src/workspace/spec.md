# Set up a workspace and its entry point

A workspace keeps knowledge, capabilities and tasks available across sessions. The root AGENTS.md tells the next agent where to start and when to stop for approval.

## Checks

The workspace specification requires a loadable workspace-kit.json, a regular AGENTS.md and a real context/ directory. Invalid settings can prevent startup. A missing root guide is an error and a blank one is a warning. Create other objects as needed.

## Recommendations

Use `wk workspace list --tree` for responsibilities, repository keys and nested links. Limit depth with `--max-depth`. The optional description in the shared marker explains responsibilities. Choose the responsible workspace based on the requested outcome.

Verify the physical root and workspace ID. With permission, use `wk workspace init --name Studio` in an existing directory. Keep existing instructions and ignore files. The minimal shared marker is `{"schemaVersion":2,"id":"studio","name":"Studio"}`. Use 1–80 lowercase ASCII letters, digits, underscores or hyphens for IDs, starting with a letter or digit. Optional fields are repositories, links, checks and exclude. Inspect direct links with `wk workspace list`. Use link or unlink with permission. Linking grants no authority.

Keep overrides for registered paths and exclusions in workspace-kit.local.json. Use local/ for machine caches and repos/ for checkouts. Both must be real directories if present. Default checks leave local data closed. With permission, use `wk check --git --json`. Tracked local data is an error, missing ignore rules warn and local.skipped means isolation was unverified. Git ignores cannot secure data or undo tracking.

New workspaces treat task/ and archive/ alike. With permission share cards, instructions, optional version records and text through Git. Common attachments are ignored by default. Put binary files and local evidence in local/. Review existing files and ignore rules separately when adopting these conventions.

## Example

A team can start with a short AGENTS.md.

```markdown
Run wk to locate the work. Use wk find and read only relevant entries.
Read the current TASK.md first. Never assume a default task. Keep advice, discussion and review read-only.
Use wk <type> before changing structure and wk check --json afterward.
Get explicit permission for new tasks or children, external tools and wider scope.
```

## Verify

Check root and workspaceId in `wk --json`, then run `wk check --json`. Confirm authorization separately.
