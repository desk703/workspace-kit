# Workspace Kit upgrade notes

**English** · [简体中文](changes.zh-CN.md) · [Home](../README.md)

Run `wk version` to check the installed CLI. These notes follow CLI versions. Only the early versions have Git tags. To try subtasks, [build from main](../README.md#quick-start).

## 1.2.0 · English and Simplified Chinese in the CLI

Rebuild from `main` and try `wk --lang en --help` or `wk --lang zh --help`. The interface follows the system unless you [set a preference with `WK_LANG`](usage.md#interface-language). Use `--json` for scripts. JSON v1 retains the same fields and status codes, with built-in instructions in English. Newly created skills use an English template. Validation still recognizes the old Chinese placeholder.

## 1.1.0 · Resume work in a subtask directory

Each top-level task can have one level of subtasks. The workspace summary still counts top-level tasks. Each subtask tracks its own status, owner, and next step. Clients can keep using JSON v1 and read the optional `kind` and `owner` fields when useful.

**Upgrade every tool that writes task files before enabling subtasks.** Older versions can mistake the parent for the current task when you work inside a subtask directory. After upgrading, try the example from the repository root.

```sh
go run ./cmd/wk task list --root examples/team-en --parent first-review
go run ./cmd/wk task prime first-review/sources --root examples/team-en --handoff
```

The list should show “Check the sources” and “Proofread the outline”. The handoff should cover only “Check the sources”. The next step is to find the original link for the second topic.

## 1.0.0 · Handoffs and conditional updates

- Run `wk task prime <id> --handoff` to see progress, evidence links, and open questions. If an older card lacks a clear decision, the summary flags it for review and leaves the file intact.
- Preview header edits with `wk task update --dry-run`. When you save, supply the revision you read with `--if-match`. External editors do not share the CLI's file lock.
- The executable includes the shared workflow guide. Projects retain their own templates, permissions, rules, and checks. Existing configurations and JSON v1 remain compatible.

See [commands and configuration](usage.md) and [client integration](client.md).
