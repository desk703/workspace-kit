# Switching to 2.0

[简体中文](changes.zh-CN.md) · [Home](../README.md)

Use a separate directory and executable. Keep the previous checkout, untracked materials, ignored files and binary until verification is complete. Version 2 does not read v1 layouts or migrate files in place.

1. Initialize an empty directory with `wk workspace init`. Review both guides. Port only trusted checks as description and command arrays. Register direct repositories with `wk repo add` and machine overrides in workspace-kit.local.json. Attach other workspaces explicitly.
2. Move reusable methods to skills/, tools to tools/, and knowledge to context/ or domains/. Convert each template into templates/task/KIND/TASK.md. Review private files before copying anything.
3. For approved tasks, choose unique flat IDs. Replace parent/child paths with Parent references. Restore actual status, scope, evidence, current work and links manually. Recreate isolated Git worktrees through the owning Git workflow. Never relocate the original .git files by hand.
4. Replace prime, inspect and task prime with `wk`, `wk task show --handoff` and explicit lists. Replace skill and workflow commands with guides and native files. Require JSON schema version 2. Verify with `wk check` and a handoff from each entry point.
5. To roll back, stop writers and return to the saved binary and its original directory. Review and transfer any work created since the switch separately. A binary downgrade alone cannot convert v2 cards.
