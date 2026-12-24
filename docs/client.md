# JSON v2

[简体中文](client.zh-CN.md) · [Commands](usage.md)

Pass `--json` to a command. Decode the envelope before processing result. Require schemaVersion 2. The version identifies the binary. root is the absolute workspace root. workspace is a display name. Both are omitted by version. This is the shape of an initial view.

```json
{
  "schemaVersion": 2,
  "version": "2.0.0",
  "root": "/example",
  "workspace": "Studio",
  "result": {
    "scope": "workspace",
    "location": ".",
    "rules": ["AGENTS.md"],
    "entries": ["context/"],
    "commands": ["wk task list", "wk task templates", "wk repo list", "wk workspace list", "wk check"]
  }
}
```

| Command | result |
| --- | --- |
| wk, workspace init | scope, location, rules, entries, commands. Optional task, current, revision, repositories and warnings |
| workspace list/link/unlink | Direct name → location map |
| task templates | Array of kind and source summaries. With KIND, one object with card, instructions and optional directories and files |
| task new/archive/restore | Task object |
| task list | Array of task objects |
| task show/update | task and revision. Full reads and previews include body. Handoff summaries can include header, current, sections, related, handoff and warnings |
| repo add/remove | Name → owner/repo map |
| repo path, version | String |
| repo list/status | Repository array with name, id, declared and path. Optional mapped and taskCopy. Status adds state and available Git facts |
| check | ok and findings. Each finding has level, path and message |

A task has id, path, title, status and kind. Optional fields are parentId, owner, next, domain, relatedDomains, repositories and archived. Parent references are IDs. Resolve relative paths from root. revision identifies the exact card bytes. Use it with `--if-match`. A preview returns the current revision alongside proposed content.

Treat missing optional fields as unknown or absent. Display strings, templates and diagnostics can vary by language. Never execute a returned string automatically. Read the original card before acting on summaries. Root discovery lists up to 12 domain entry points, then points to domains/. It does not enumerate cards.

Exit 0 indicates success. Exit 2 indicates usage errors. Other failures normally exit 1 and write diagnostics to stderr. A completed check with findings returns structured stdout and exits 1. A missing checkout reports state unavailable in repo status. Use check --git to fail on unavailable checkouts. Explicit check run streams the selected process, propagates positive exit codes and has no JSON mode.
