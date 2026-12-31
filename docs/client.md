# JSON v2

[简体中文](client.zh-CN.md) · [User guide](usage.md) · [Conventions](workspace.md)

Pass `--json` to a command. Decode the envelope before processing result. Require schemaVersion 2. The version identifies the binary. root is the absolute workspace root. workspace is a display name. Version, type specifications and update checks omit workspace identity and paths. This is the shape of an initial view.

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
    "commands": ["wk task list", "wk repo list", "wk workspace list", "wk check", "wk check list", "wk find", "wk workspace", "wk context", "wk domain", "wk skill", "wk tool", "wk task", "wk repo", "wk todo"]
  }
}
```

| Command | result |
| --- | --- |
| wk, workspace init | scope, location, rules, entries, commands. Optional task, goal, authorization, current, revision, repositories and warnings |
| workspace / context / domain / skill / tool / task / repo / todo | id, title and body. The body contains one complete Markdown page including its heading |
| find | Array of capabilities with kind (domain, skill or tool), id, path and optional domain and description. Domain entries and shared capabilities omit domain |
| workspace list --tree | Root of the workspace tree described below |
| todo list/show/new/promote/update/remove | Local records, lists or removal as described below |
| workspace list/link/unlink | Link array with name, id, declared, mapped, located, state and optional path |
| task new/archive/restore | Task object |
| task list | Array of task objects |
| task snapshot | path, revision, dryRun and versions |
| task show/update | task and revision. Full reads and previews include body. Handoff summaries can include header, goal, authorization, current, sections, related, handoff and warnings |
| repo add/remove | Name → owner/repo map |
| repo path, version | String |
| update --check | current, optional latest (without v), available, major, updated (always false for checks). No latest on dev builds or when no release exists. Notify only if available is true |
| repo list/status | Repository array with name, id, declared and path. Optional mapped and taskCopy. Status adds state and available Git facts |
| check list | Name → description map without command arguments |
| check | ok and findings. Each finding has code, level, path, message and suggestion |

A task has id, path, title, status and kind. Optional fields are sourceTodo, parentId, owner, next, domain, relatedDomains, repositories, taskCopies and archived. Parent references are IDs. Resolve relative paths from root. revision identifies the exact card bytes. Use it with `--if-match`. A preview returns the current revision alongside proposed content.

Treat missing optional fields as unknown or absent. Display strings, specifications and diagnostics can vary by language. Never execute a returned string automatically. Read the original card before acting on summaries. Root discovery lists up to 12 domain entry points, then points to domains/. It does not enumerate cards.

Exit 0 indicates success. Exit 2 indicates usage errors. Other failures normally exit 1 and write diagnostics to stderr. A completed check with errors returns structured stdout and exits 1. A missing checkout reports state unavailable in repo status. Use check --git to fail on unavailable checkouts. Explicit check run streams the selected process, propagates positive exit codes and has no JSON mode.

### Type specifications

Startup includes eight standalone type commands in `result.commands`. For example, `wk task --lang en --json` returns only schemaVersion, version and result. The result has id (task), title and body. A valid `--root` causes no workspace access. Standalone Guide and template queries and their JSON have been removed. Unsupported commands exit 2. Never execute examples automatically.

## Rust clients

**Breaking Rust changes.** Pass `kit_core::Language::{English, Chinese}` to `Workspace::init` and `TaskEditor::create`. Remove uses of `TemplateLanguage`, `Template`, `TemplateIssue`, `Workspace::template`, `Workspace::templates`, `Error::Template`, `CheckIssue::TemplateDirectory` and `CheckIssue::Template`. Handle `Error::InvalidKind`, `CheckIssue::SkillMetadata` and `CheckIssue::SkillDescription { max_chars }`. Exhaustive matches also need `Issue::AmbiguousSkill`, `Warning::AmbiguousSkills` and `CheckIssue::AmbiguousSkill` for name collisions. Rust callers pass the classification explicitly. The CLI defaults to general. Use this example only after permission to create a task.

```rust
use kit_core::{Change, Language, Task, TaskId, Workspace};

fn create_review(ws: &Workspace) -> Result<Task, kit_core::Error> {
    let id = TaskId::new("review")?;
    ws.task_editor().create(&id, "prd", Language::English, &Change::default())
}
```

Use an absolute path with `kit-core`. Use `Workspace::open` for an exact root or `Workspace::discover` for a supplied starting directory. Retain `root()`, `id()`, the task ID and the original `Revision` together. Preview and conditionally commit on the same handle. `Workspace::preview` and `Workspace::update` use the same configuration, exclusion and reference checks as `task_editor()`. On `Error::Conflict` preserve the draft, select the root again and reread the card. `check()` is offline. Request `check_git()` explicitly. `check_command()` returns an argument vector for the host to authorize.

- Startup and handoff warnings belong to `result.warnings`. A missing guide can leave a usable task view. A scoped preview ranks the primary domain, related domains in card order, then shared entries. Explicit `find` searches the entire workspace.
- For `task list` and `find`, read `incomplete` and `warnings` at the top level even when `result` is empty. Only a partial task inventory supplies both counts. Protected items can cause a partial inventory with zero invalid entries. A complete filtered list omits both counts.
- A missing peer can retain a proposed `path` with `located: false`. A protected, linked or invalid marker can leave `path` absent. Require `state: verified` to establish the declared ID. This grants no additional permissions.

### Offline validation

A completed `wk check --json` writes `result.ok` and the `result.findings` array to stdout. No findings yields `[]`. Each finding contains `level`, `code`, `path`, `message` and `suggestion`. Use levels and codes for decisions. Text varies by language and may retain a parser's original diagnostic. Paths are workspace-relative. Link errors use the registered key.

Warnings alone leave the exit code at 0. Errors set `ok=false` and exit 1 with a report on stdout. Loading failures exit 1 and usage errors exit 2, both with stderr only. Require a complete report before accepting a check. Plain `wk check` prints `OK` when there are no findings. Only `--git` requests local Git inspection. `check list` returns descriptions. `check run NAME` forwards the external command’s streams and exit status and rejects JSON.

### Initialization

`wk workspace init --json` returns the root view with `result.scope` set to `workspace` and `result.location` set to `.`. Bind subsequent calls to the returned physical `root` and `workspaceId`. The default target is the current directory. An explicit `--root` must exist. Omit `--id` for a generated ID. An empty ID, conflicting IDs or roots, or a missing value such as `--name --help` exits 2. Use `--name=--help` for literal text. A malformed ID, existing marker, invalid local settings or protected destination exits 1.

If initialization succeeded but the subsequent read, lock release or output failed, stderr reports publication and the process exits 1. Discard incomplete JSON, reopen the intended root and inspect the marker and support files before any retry.

### Task operations

- `task new ID` writes only TASK.md and AGENTS.md with status planned. The classification field kind defaults to general. Use `task list --kind KIND` for exact matching.
- `task new ID`, `task archive ID` and `task restore ID` return a task directly. Inspect `result.path` and `result.archived`. Read the revision with `task show ID`, adding `--archived` for the archive. Restore before editing an archived task.
- `task update [ID] --dry-run` returns `result.task`, the proposed `result.body` and the **original** `result.revision`. Commit the same edits against the same root and ID with that revision as `--if-match`. Success returns the new revision and omits the body. Reread and confirm on a conflict. Equal revisions can identify identical copies or content that changed and was later restored.
- Omitted update options retain the original value. Explicit empty values such as `--owner=` clear optional fields. Use commas for lists. Use `--owner=--dry-run`, `--next=--help` or `--root=--dry-run` for literal option text. A separate option or `--` cannot stand in for a missing write argument, even with surrounding whitespace. An empty `--if-match=` is a usage error with exit 2. Missing changes, invalid references, busy locks and stale revisions exit 1 with diagnostics on stderr only.

**Rejection before a write.** `--owner --dry-run` lacks a value and exits 2 before accessing the workspace. Conflicting nonempty roots or revisions, clearing an earlier nonempty constraint, or disabling an enabled preview or help flag also cause exit 2. Identical repeats and ordinary field overrides are allowed. Read-only `task list --query --help` still searches for the literal term.

**Output failure.** If a successful create, update commit, snapshot, archive or restore cannot write or flush stdout, the CLI exits 1. Stderr states that the change was committed and includes the I/O cause. JSON may be partial. Reread the actual location and revision using the same root and ID before deciding what to do. Never retry automatically. Queries, previews and help do not claim a commit on delivery failure.

Build the argument vector in order, with global flags, the command, its positional argument and command flags. A `--` ends the current flag set. Later flags cannot restart command selection. Explicit roots collapse parent segments before resolving remaining links. Verify the physical `root` in both preview and commit responses. Creation checks both files and exclusions on the destination volume. Conflicts with reserved output slots, cross-filesystem moves and moves involving update locks, nested checkouts or Git administrative data exit 1. Do not retry with a case variant.

**Language selection.** `--lang zh` and `--lang en` work both before and after `task list` without changing the JSON schema.

### Version records and comparisons

`task snapshot [ID]` returns a workspace-relative path, the card revision, the preview flag and the proposed or saved `result.versions`. The file contains only the version object below. These sample IDs are fictional. `--if-match` compares only the TASK.md revision. It does not reserve the previewed Git state. The write rechecks the checkouts. The optional `result.versions` in `task show --handoff` is present only with a record, including in the archive. Invalid records fail handoff and comparison. Plain `task show` can still read the card.

```json
{
  "schemaVersion": 1,
  "repositories": {
    "client": {
      "id": "orchard/client",
      "base": "1111111111111111111111111111111111111111",
      "commit": "2222222222222222222222222222222222222222",
      "branch": "feature/resize"
    }
  }
}
```

For a task with a record, each `repo status` row adds `expected` (the corresponding repository version object) and `comparison`. The existing `state` retains its meaning. A dirty checkout takes precedence as `modified`. Otherwise compare commits for `matched` or `different`. An absent copy is `missing`. Unverifiable identity or status gives `unavailable`. Inspect each row even on successful exit. Both fields are absent without a record.

Rust callers can use `TaskEditor::snapshot`, `Workspace::versions_for` and `Repository::comparison`. Supply `expected` in Repository literals and handle `Error::Versions` and `CheckIssue::Versions` in exhaustive matches.

## Reading results safely

- Use `code` and `level` for [check findings](workspace.md#checks-and-repairs). Allow new codes. Only `error` fails a completed check. Treat localized `suggestion` as advice. With `--git`, surface `local.skipped` even when `ok` is true. Local isolation was not verified.
- The optional startup `capabilities` preview contains the same items as `find`. More than six in scope sets `moreCapabilities: true`. Use `wk find --json` for the full catalog. No matches returns an empty array. Invalid entries or ambiguous normalized Skill IDs add `incomplete: true` and `warnings` to the find envelope. Retain each original id and path. Resolve collisions before selecting a package.
- `workspaceId` identifies the workspace. Each link is registered. `located` means a valid target marker was read. `state` is verified, mismatch or unavailable.
- Empty `authorization` in startup or handoff means unconfirmed. Duplicate, fenced or overlong sections (over 1600 characters) are withheld with a warning. Indented examples, mixed or multiline comments and blockquotes can also make authorization unreliable. Read `task.path`. Treat `related` links as hints. Use `task.parentId` for the parent relationship.
- A partial `task list` adds `incomplete: true`, `warnings`, `validCount` and `invalidCount` to the envelope. Counts cover visible entries before filtering. Excluded items count toward neither total. Missing entry files, bad states, duplicate active/archive IDs and invalid parent chains can make the result partial.
- Startup and `repo list` return unverified or unavailable. Unsafe selection leaves path empty and fails `repo path`. Status can return clean, modified or unavailable. Check state even when a path is present.

## Tree and Todo results

- The result of `workspace list --tree` is the root node. Nodes have id, state, repositories (key to owner/repo), children, repeated, truncated and incomplete. Child nodes have a link key. Name and description are optional. Repeated nodes stop expanding. Depth limits set truncated. Mismatches, inaccessible peers and the tree-wide 256-edge budget propagate incomplete to ancestors.
- `todo new/show/update/promote` return id, workspaceId (responsible workspace), optional sourceWorkspaceId, optional repos, status, title, background, expect, progress and result (outcome). The top-level workspaceId identifies the workspace being accessed. Status is open, in_progress, done or dismissed. Promotion also returns the new local taskId.
- `todo list` returns an array of records. `todo remove ID` returns removed (one ID).
- A task may cite a Todo ID in sourceTodo. Rust callers use `Workspace::new_todo` (file language last), `todo`, `todos` and `change_todo(id, action)`. The record type is `todo::Todo`. See `Error::Todo` for failures.
