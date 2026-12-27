# Set up a workspace and its entry point

A workspace keeps knowledge, capabilities and tasks available across sessions. The root AGENTS.md tells the next agent where to start and when to stop for approval.

## Checks

The workspace specification requires a loadable workspace-kit.json, a regular AGENTS.md and a real context/ directory. Invalid settings can prevent startup. A missing root guide is an error and a blank one is a warning. Create other objects as needed.

## Recommendations

Check the workspace boundary first in an existing directory. Once authorized, use `wk workspace init --name Studio` to initialize it and preserve existing instructions. Share conventions through Git. Keep machine paths and caches local. Avoid duplicating the capability catalog in the root guide.

## Example

A team can start with a short AGENTS.md.

```markdown
Run wk to locate the work. Use wk find and read only relevant entries.
Consult wk guide before creating or changing objects. Run wk check --json afterward.
Confirm authorization before creating tasks, running tools or expanding scope.
```

## Verify

Check root and workspaceId in `wk --json`, then run `wk check --json`. Confirm authorization separately.
