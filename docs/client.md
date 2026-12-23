# Client integration · JSON v1

**English** · [简体中文](client.zh-CN.md) · [Home](../README.md)

Agents and desktop apps use the same CLI. Choose a version of `wk`, launch the executable directly, and pass each argument separately. Include the workspace root and preserve spaces and non-ASCII characters in paths.

```sh
wk version --json
wk prime --root "Example Studio" --json
wk task list --root "Example Studio" --json
wk inspect --root "Example Studio" --json
```

A successful JSON command exits with code 0 and writes one UTF-8 JSON object to stdout. Invalid arguments return 2. Workspace errors normally return 1. Read diagnostics from stderr. A failed `skill check` can also return a structured report. The separate `check run` command forwards the child process's output and exit status and has no JSON mode.

The interface language affects human-readable output and stderr. Given the same workspace and inputs, `--lang` and `WK_LANG` leave JSON unchanged. Status codes such as `review` stay fixed. Task bodies and custom descriptions retain the author's text. Starting with 1.2, built-in messages in fields such as `startup`, `instructions`, and `handoff` use English. Base client logic on structured fields and codes, and treat prose as display text.

## Task data

Run `wk prime --root examples/team-en --json` from the repository root. Here is an excerpt. Field order may vary.

```json
{
  "schemaVersion": 1,
  "workspace": "Example Studio",
  "tasksDir": "work",
  "guide": "workflow/guide.md",
  "counts": {"active":0,"blocked":0,"review":1,"planned":0,"done":1,"unknown":0},
  "tasks": [
    {
      "id": "first-review",
      "path": "work/first-review/TASK.md",
      "title": "Choose topics for the first issue",
      "status": "review",
      "next": "Editor to approve the shortlist"
    }
  ]
}
```

- `counts` covers every card in the current scope. `prime` shows up to five tasks that need attention. `task list` returns all summaries by default. An empty `tasks` array in `prime` can mean that every task is done or has an unknown status.
- Since 0.2, successful responses can include a `warnings` array of strings. An unreadable card keeps its path and counts as `unknown`. A missing explicitly configured task directory also generates a warning. Show warnings alongside the remaining results.
- `guide` and `next` are optional. Summaries omit the next step for completed tasks and tasks with unknown status. See [task cards](usage.md#task-cards).
- `inspect` returns `workspace`, `tasksDir`, a `skills` array of paths, and maps for `repositories` and `checks`. Optional fields include `workflow`, `guide`, `taskTemplate`, `repositoryManifest`, and `exclude`. Wait for an explicit request before running any check.
- `version` returns a version string. `init` returns `path` and `task new` returns `task`. The protocol's `schemaVersion` evolves independently of the CLI version. Ignore unrecognized fields. If the schema version is unsupported, keep the previous view and notify the user.

## Commands and fields added in 1.0

The schema version remains 1. The `prime`, `task list`, and `inspect` responses include `root` and `version`. The `prime` response adds `startup`. The `inspect` response identifies `config`, `skillsDir`, and `routes`. The `workflow` response provides `topic`, `instructions`, and project entry points. Filters affect `tasks` while leaving `counts` unchanged.

The `task prime`, `task show`, and `task update` commands return `root`, `task`, `local`, and `revision`. The revision is the SHA-256 digest of the card's raw bytes.

- `task prime` can include `header`, `current`, `related`, `sections`, `resume`, `handoff`, and `warnings`.
- `task show` includes `body`.
- `task update --dry-run` returns the original revision and the proposed body. To save, pass the original revision with `--if-match`. A successful write returns the new revision.

The `skill list` and `skill check` commands provide `skills`, `routes`, and `issues`. A validation failure returns a report and exits with code 1. The `skill new` and `skill show` commands provide a `skill` object.

Both `repo list` and `repo status` return a `repositories` array with `declared`, `path`, `mapped`, and any available local status fields. The `repo path` command provides `path` and `repository`.

## Task resolution and subtasks in 1.1

The protocol still uses `schemaVersion: 1`. By default, `prime` and `task list` count and return only top-level tasks. Use `task list --parent first-review` to select the direct subtasks of one parent. The response includes `parentId`. Counts cover that parent's subtasks before filtering. The `tasksDir` field still names the workspace's task directory.

A task can include `parentId`, `kind`, and `owner` strings. A subtask's `id` is its full lookup key. Run `wk prime --json` inside `examples/team-en/work/first-review/subtask/sources` to get a response with the following `context` fields.

```json
{
  "state": "resolved",
  "config": "workspace-kit.json",
  "workflow": "workflow/team.json",
  "guide": "workflow/guide.md",
  "rules": ["AGENTS.md"],
  "task": {
    "id": "first-review/sources",
    "parentId": "first-review",
    "path": "work/first-review/subtask/sources/TASK.md",
    "title": "Check the sources",
    "kind": "research",
    "owner": "Research editor",
    "status": "active",
    "next": "Find the original link for the second topic"
  },
  "parentPath": "work/first-review/TASK.md",
  "local": "work/first-review/subtask/sources/local"
}
```

| `context.state` | Client behavior |
| --- | --- |
| `resolved` | Use the supplied `task` and `revision`. The current task can be complete or absent from the five-item summary. |
| `none` | No task is selected. Ask for a task ID before editing. |
| `unresolved` | Show `reason`. The CLI could not safely identify a task. |

The last two states omit `task`. Never guess the target from the summary. Treat a missing `context` from an older CLI as unresolved.

- `config` is the filename or `defaults`. The `rules` list runs from the root to the current directory. The `routes` list points to skill selection guides. For `task prime`, these fields are at the top level and rules follow the selected card's directory. Optional `resume` points to a sibling `NEXT.md`. The `local` path may be absent on disk for a manually created task.
- Identify a card by `root` and `task.path`. Pass the full `task.id` to the CLI and use the path it returns. Subtask details include `parentPath`. Send the root, full ID, and revision together for updates. Two cards with identical contents can have the same revision.
- Existing top-level tasks and configurations need no migration. Upgrade writers to 1.1 or later before using subtasks. Earlier clients cannot parse compound IDs and can select the parent by mistake.

## Desktop clients

Match sessions by workspace root and relative card path. Keep a separate, stable session ID because directory names can change between checkouts. Read progress from the card. The client manages pinning, archiving, session restoration, worktree repair, and local permissions. Completing a task leaves its directory in place.

Discard late responses after switching workspaces. On failure, mark the previous result as stale and let the user open the original file. Each client project is responsible for its integration and user experience tests.
