# User guide

[简体中文](usage.zh-CN.md) · [Home](../README.md) · [Workspace conventions](workspace.md) · [JSON v2](client.md)

## Install wk

Download the matching [release](https://github.com/desk703/workspace-kit/releases), verify the archive against `SHA256SUMS`, then extract it. Add the directory containing `wk` or `wk.exe` to the agent's PATH. Verify with `wk version` in its terminal.

Using Rust 1.89 or later, run `cargo build --release --locked -p wk-cli` at the source root. The executable is `target/release/wk` (`wk.exe` on Windows). Add its directory to PATH. Source builds report dev and skip upgrades. Release versions and JSON schema versions are independent.

## Entry points

Run `wk`. Discovery stops at the nearest workspace-kit.json or Git boundary, including worktrees. From a nested repository, select the outer workspace with `--root DIR` and specify a task ID. Use `wk --help`. Put positional arguments before flags.

English is the default. Set `WK_LANG=zh` for Chinese. Only `WK_LANG=auto` follows LC_ALL, LC_MESSAGES, LANG and the system locale in order. A one-time `--lang en|zh|auto` takes precedence. Existing files keep their language.

## Versions and upgrades

- After initialization or task creation, an agent with network permission may run `wk update --check --json` once. It queries GitHub Latest without workspace data and times out after five seconds. Mention available upgrades and ignore lookup failures. Ordinary commands never query for updates.
- Query with `wk update --check [--json]`. A development build answers offline. A workspace root, an explicit false `--check`, or a combined check and major upgrade is a usage error. JSON is available only for the query.
- Run `wk update` only on request. It checks the official archive's SHA-256, contents and version before replacing only the executable. Major upgrades require approval after reviewing release notes and the `--major` flag. Downgrades are blocked. Install manually in read-only locations.
- A checksum detects corruption. An attacker replacing both the archive and the checksum could escape detection.

## Start or join a workspace

- In a new directory, run `wk workspace init --name Studio`. Add `--id studio` to supply a stable ID. Existing instructions and Git rules are preserved. An existing configuration blocks initialization. Commit the generated context/.gitkeep if the directory is otherwise empty.
- In an existing checkout, run `wk` and follow AGENTS.md. For a structural review, run `wk check --json`, make authorized repairs and repeat. See [checks and repairs](workspace.md#checks-and-repairs) for Git isolation and diagnostics.
- To link another initialized workspace, run `wk workspace link notes ../notes`. List direct links with `wk workspace list`. Remove just the reference with `wk workspace unlink notes`.

## Discover domains and capabilities

Run `wk` inside [first-review](../examples/team-en/task/first-review) to see its scope and relevant guides. Use `wk find survey` to search by ID or description, or `wk find --kind tool --json` to list tools. Select domain, skill or tool. For a new entry, follow the [naming and header conventions](workspace.md#domains-and-capabilities).

## Creating or changing a workspace object

Use `wk guide` for the offline index and `wk guide tool` for the tool page alone. Both work before initialization. New default root instructions explain when to consult the guides. Existing workspaces keep their files and can discover the command through `wk` navigation.

For example, check for overlap with `wk find --kind tool` and consult the [tool guide](../crates/wk-cli/guides/tool.md). Once authorized, create the entry, check structure with `wk check --json` and confirm discovery with `wk find`. Reading guides never creates objects, installs programs or grants permission to act. Use `wk task templates` and `wk task new` for tasks.

[All topics and authoring standards](guide.md)

## Tasks

After explicit approval, use `wk task templates` to choose a starting point. These commands illustrate a handoff and an update preview.

```sh
wk task new export --kind dev
wk task new verify --kind research --parent export
wk task list --parent export --kind research
wk task show verify --handoff --json
wk task update verify --status active --next "Check sources" --dry-run
```

Within the task, omit its ID for show and update. Read the full card with `wk task show`. Check authorization and pass the last revision to `--if-match REV` when applying an update. Use an empty value to clear a reference. See `wk task update --help` for options and [tasks and templates](workspace.md#tasks-and-templates) for file formats.

Archive with `wk task archive verify`, find it with `wk task list --archived` and restore with `wk task restore verify`. Before moving a task, relocate checkouts through Git and clear requirements with `--task-copies ""`. Kit checks hidden paths too. Nested workspaces, links, Git metadata (including bare repositories and separate Git directories) or unverifiable contents can block a move. Check `git worktree list` and `git status` before retrying.

## Repositories and checks

Register a repository with `wk repo add api example/api`. For an isolated checkout, run `wk task update export --repos api --task-copies api` and prepare the [required copy](workspace.md#sharing-and-isolation) separately. This command records the requirement only.

- `wk repo path api` locates a checkout. Verify the branch and revision with `wk repo status --task export` before editing. Inside a task, list, path and status default to that task. Git checks the origin owner/repo suffix without authenticating the server. Upstream differences use local references.
- `wk repo remove api` drops the registration. Clear references in active and archived cards, template headers and local mappings first. An incomplete inventory blocks removal.
- `wk check --git` includes checkout verification. `wk check list` lists external checks. Only `wk check run NAME` executes a selected command from the workspace root. Review it first.

## Sharing an existing workspace

1. Run `wk workspace init` in an empty directory for a new workspace. For an existing one, check its ID, repositories and links, then configure any local paths.
2. Place templates under `templates/task/<kind>/`. Use flat task IDs unique within each workspace and record Parent on the child. Verify status, permissions, references, evidence and actual checkouts against each original card. Relocate worktrees through Git.
3. For local-only tasks ignore `/task/` and `/archive/`. For shared tasks include both AGENTS.md and TASK.md plus required parent cards. Exclude private material and checkouts. Verify with `git check-ignore -v` and `git ls-files`. Ignore rules do not untrack existing files.
4. Update scripts for [JSON v2](client.md), run `wk check` in a fresh checkout and try a handoff.
