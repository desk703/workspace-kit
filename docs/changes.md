# Switching to 2.0

[简体中文](changes.zh-CN.md) · [Home](../README.md)

Use a separate directory and executable. Keep the previous checkout, untracked materials, ignored files and binary until verification is complete. Version 2 does not read v1 layouts or migrate files in place.

1. Initialize an empty directory with `wk workspace init`. Review both guides. Port only trusted checks as description and command arrays. Register direct repositories with `wk repo add` and machine overrides in workspace-kit.local.json. Attach other workspaces explicitly.
2. Move reusable methods to skills/, tools to tools/, and knowledge to context/ or domains/. Convert each template into templates/task/KIND/TASK.md. Review private files before copying anything.
3. For approved tasks, choose unique flat IDs. Replace parent/child paths with Parent references. Restore actual status, scope, evidence, current work and links manually. Recreate isolated Git worktrees through the owning Git workflow. Never relocate the original .git files by hand.
4. Replace prime, inspect and task prime with `wk`, `wk task show --handoff` and explicit lists. Replace skill and workflow commands with guides and native files. Require JSON schema version 2. Verify with `wk check` and a handoff from each entry point.
5. To roll back, stop writers and return to the saved binary and its original directory. Review and transfer any work created since the switch separately. A binary downgrade alone cannot convert v2 cards.

## Choose how to share tasks

Initialization creates README.md, AGENTS.md, workspace-kit.json and context/ only. Review these example rules in a separate checkout. Kit leaves the workspace ignore policy untouched.

**Local tasks and history.** Share the workspace guides and knowledge.

```gitignore
/workspace-kit.local.json
/repos/
/task/
/archive/
```

**Shared cards.** Remove any old rule ignoring all of task/. Review the files you share. These rules allow reviewed archive cards as well.

```gitignore
/workspace-kit.local.json
/repos/
/task/*/repos/
/task/*/local/
/archive/*/repos/
/archive/*/local/
```

For local history only, ignore `/archive/` instead. A shared child needs its archived parent on other machines too. Check relationships first. Review card text separately for private material.

- Check the effective rules with `git check-ignore -v --no-index task/demo/TASK.md task/demo/AGENTS.md task/demo/local/sample`. Commit both AGENTS.md and TASK.md for every shared task. Run `wk check` in a fresh checkout. Git omits empty directories, so commit useful background under context/ or recreate the directory after checkout.
- Compare `git ls-files` and `git status --ignored --short`. New rules do not untrack existing files or erase history. Follow team procedures for sensitive tracked material. Kit leaves the index untouched.

## Updating scripts

| Previous entry | v2 replacement |
| --- | --- |
| `wk prime` | `wk --json` at the working location. The root has no current task |
| `wk inspect` | `wk --json` for orientation, then explicit `wk task list --json`, `wk workspace list --json` or `wk repo list --json`. Use `wk check --json` for structural validation |
| `wk task prime ID` | `wk task show ID --handoff --json` for a summary. Omit `--handoff` to read the card |
| `wk workflow`, `wk skill` | Read guides and relevant Skill files. Use `wk task templates` for starters. Discover checks with `wk check list --json` and explicitly run a reviewed check with `wk check run NAME` |
| `tasksDir` | Remove the setting. Active work lives under `task/`. Use the returned `task.path` or list item's `path`. Select history with `--archived` |

Follow the [client contract](client.md). Check the exit code, envelope `schemaVersion == 2` and expected `workspaceId` before consuming `result`. Display names and paths may change. Version queries omit workspace fields.

- A successful list may carry `incomplete: true`. Surface envelope `warnings`, `validCount` and `invalidCount`. Counts precede filtering and exclude protected entries. Stop bulk writes on incomplete inventories. Run `wk check` separately and preserve findings on nonzero exit. It checks visible structure only.
- Shared and machine `exclude` rules are additive. They apply to Kit discovery, access and moves. Hosts, Git and external checks have separate permissions.
- `unverified` only identifies a location. Stop on `unavailable`. After `wk repo status --json` check each repository's `clean` or `modified` state, branch and commit. Use `wk check --git` for a nonzero exit on unavailable checkouts. No state conveys permission to write.

Keep distinct executable paths and directories while testing both versions. Switch both together on rollout or rollback to avoid PATH ambiguity.
