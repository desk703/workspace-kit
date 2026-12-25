# JSON v2

[简体中文](client.zh-CN.md) · [Commands](usage.md)

Pass `--json` to a command. Decode the envelope before processing result. Require schemaVersion 2. The version identifies the binary. root is the absolute workspace root. workspace is a display name. Both are omitted by version and update checks. This is the shape of an initial view.

```json
{
  "schemaVersion": 2,
  "version": "1.0.0",
  "root": "/example",
  "workspace": "Studio",
  "workspaceId": "studio",
  "result": {
    "scope": "workspace",
    "location": ".",
    "rules": ["AGENTS.md"],
    "entries": ["context/"],
    "commands": ["wk task list", "wk task templates", "wk repo list", "wk workspace list", "wk check", "wk check list", "wk find"]
  }
}
```

| Command | result |
| --- | --- |
| wk, workspace init | scope, location, rules, entries, commands. Optional task, goal, authorization, current, revision, repositories and warnings |
| find | Array of capabilities with kind (domain, skill or tool), id, path and optional domain and description. Domain entries and shared capabilities omit domain |
| workspace list/link/unlink | Link array with name, id, declared, mapped, located, state and optional path |
| task templates | Array of kind and source summaries. With KIND, one object with card, instructions and optional directories and files |
| task new/archive/restore | Task object |
| task list | Array of task objects |
| task show/update | task and revision. Full reads and previews include body. Handoff summaries can include header, goal, authorization, current, sections, related, handoff and warnings |
| repo add/remove | Name → owner/repo map |
| repo path, version | String |
| update --check | current, optional latest (without v), available, major, updated (always false for checks). No latest on dev builds or when no release exists. Notify only if available is true |
| repo list/status | Repository array with name, id, declared and path. Optional mapped and taskCopy. Status adds state and available Git facts |
| check list | Name → description map without command arguments |
| check | ok and findings. Each finding has code, level, path, message and suggestion |

A task has id, path, title, status and kind. Optional fields are parentId, owner, next, domain, relatedDomains, repositories, taskCopies and archived. Parent references are IDs. Resolve relative paths from root. revision identifies the exact card bytes. Use it with `--if-match`. A preview returns the current revision alongside proposed content.

Treat missing optional fields as unknown or absent. Display strings, templates and diagnostics can vary by language. Never execute a returned string automatically. Read the original card before acting on summaries. Root discovery lists up to 12 domain entry points, then points to domains/. It does not enumerate cards.

Exit 0 indicates success. Exit 2 indicates usage errors. Other failures normally exit 1 and write diagnostics to stderr. A completed check with errors returns structured stdout and exits 1. A missing checkout reports state unavailable in repo status. Use check --git to fail on unavailable checkouts. Explicit check run streams the selected process, propagates positive exit codes and has no JSON mode.

## Reading results safely

- Branch on `code` and `level` for diagnostics. Only `error` makes a completed check fail. For example, `discovery.guide` and `capability.unknown-domain` are errors, while `discovery.description` is a warning. With `--git`, `local.tracked` is an error and `local.ignore` a warning. Treat `suggestion` as advice and tolerate new codes.
- The optional startup `capabilities` preview contains the same items as `find`. More than six in scope sets `moreCapabilities: true`. Use `wk find --json` for the full catalog. No matches returns an empty array. Invalid entries add `incomplete: true` and `warnings` to the find envelope.
- `workspaceId` identifies the workspace. Each link is registered. `located` means a valid target marker was read. `state` is verified, mismatch or unavailable.
- Empty `authorization` in startup or handoff means unconfirmed. Duplicate, fenced or overlong sections (over 1600 characters) are withheld with a warning. Indented examples, mixed or multiline comments and blockquotes can also make authorization unreliable. Read `task.path`. Treat `related` links as hints. Use `task.parentId` for the parent relationship.
- A partial `task list` adds `incomplete: true`, `warnings`, `validCount` and `invalidCount` to the envelope. Counts cover visible entries before filtering. Excluded items count toward neither total. Missing entry files, bad states, duplicate active/archive IDs and invalid parent chains can make the result partial.
- Startup and `repo list` return unverified or unavailable. Unsafe selection leaves path empty and fails `repo path`. Status can return clean, modified or unavailable. Check state even when a path is present.

[Migration and rollback](usage.md#migration-and-rollback) · [Legacy command reference](https://github.com/desk703/workspace-kit/blob/483ee40eb08aea0c09d737244cabee4c174ae6ab/docs/changes.md)
