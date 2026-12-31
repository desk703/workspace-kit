# User guide

[简体中文](usage.zh-CN.md) · [Home](../README.md) · [Workspace conventions](workspace.md) · [JSON v2](client.md)

Use `wk help` or `wk --help` for the overview and `wk <type>` for conventions. Use `wk task --help` for task syntax or `wk task update --help` for just that operation, its options and safeguards. Help works offline even outside a workspace. See the [design decisions](design.md).

## Install wk

Download the matching [release](https://github.com/desk703/workspace-kit/releases), verify the archive against `SHA256SUMS`, then extract it. Add the directory containing `wk` or `wk.exe` to the agent's PATH. Verify with `wk version` in its terminal.

Using Rust 1.89 or later, run `cargo build --release --locked -p wk-cli` at the source root. The executable is `target/release/wk` (`wk.exe` on Windows). Add its directory to PATH. Source builds report dev and skip upgrades. Release versions and JSON schema versions are independent.

## Start or join a workspace

In an existing empty directory, run `wk workspace init --name Studio`. Supply `--id studio` for a stable ID of your choice. Existing guides and Git ignore rules are preserved. An existing shared configuration blocks initialization. Commit the generated `.gitkeep` to retain an empty `context/` directory.

In an existing workspace, read the root `AGENTS.md` and run `wk`. Discovery walks up to the nearest `workspace-kit.json` and stops at a Git repository or worktree boundary. From a nested repository, specify the outer root with `--root DIR` and provide a task ID. On handoff, run `wk check --json`, make authorized repairs and repeat. See [workspace conventions](workspace.md) for diagnostics.

Use `wk --help` for syntax. Put positional arguments before flags. English is the default. Set `WK_LANG=zh` for Chinese. Only `auto` consults LC_ALL, LC_MESSAGES, LANG and the system locale in order. A one-time `--lang en|zh|auto` takes precedence over WK_LANG. Existing files keep their language.

## Directories and scope

The [minimal workspace](../examples/minimal) requires only the first three entries. Create the rest as needed, including the required entry file for each object. All paths below start at the same workspace root.

```text
workspace-kit.json                  Identity and shared registrations
AGENTS.md                           Workspace instructions
context/                            Shared knowledge, optional AGENTS.md for navigation

domains/<id>/AGENTS.md              Decision rules, evidence and sources
skills/<id>/SKILL.md                Reusable method, optionally with scripts and resources
tools/<id>/AGENTS.md                Operation, requirements and risks

todo/<id>.md                        One local Markdown file per Todo
task/<id>/AGENTS.md                 Instructions for taking over this task
task/<id>/TASK.md                   Goal, authorization, status, evidence and next step
task/<id>/versions.json             Optional repository identities, baselines and handoff revisions
archive/<id>/                       Archived task folder, restore before updating

repos/<name>/                       Default checkout
task/<id>/repos/<name>/             Required task-specific checkout
workspace-kit.local.json            Local path mappings and exclusions
local/                              Machine data for this workspace
task/<id>/local/                    Private inputs and runtime files for this task
```

- **Boundary.** The [shared marker](../examples/minimal/workspace-kit.json) needs only `schemaVersion`, `id` and `name`. No `config/` directory is necessary. Repositories, links, checks and exclusions are optional. Local mappings can override registered entries only.
- **Domains.** Domains, skills and tools are peers. A card selects primary and related domains. In v2 the name prefix associates `research-verify` with `research`. The `common-ratio` tool is shared. Skills can reference tools in their instructions. Check [naming rules](workspace.md#domains-and-capabilities) before adding an entry.
- **Task materials.** Inside `task/<id>/` use `docs/` for plans, `test/` for focused checks and `output/` for deliverables. Parent and child folders are peers. Record the parent ID on the child. Marking a task done leaves it in place.
- **Other directories.** Keep project directories such as `Product/` and `scripts/` and refer to them from workspace or domain guides. Ordinary files never become `wk find` entries automatically.

## Writing the root AGENTS.md

Adapt this example to your team. It uses current commands. The [full default instructions](../crates/kit-core/src/workspace/workspace.en.txt) generated at initialization also cover local isolation and updates.

```markdown
# Start here

Run wk to locate your work. Context holds shared conventions. Domains identify
decision rules. Skills describe methods. Tools perform operations. Tasks record deliveries.

Inside a task read TASK.md for the goal, scope, authorization, progress and next step.
Outside a task use wk task list only to look for work. Never assume a default task.
Use wk find as needed. Follow domain guides to methods, tool instructions and sources.

Keep questions, discussions and reviews read-only. Creating tasks or subtasks requires explicit permission.
Get permission before running external tools or expanding scope. Check wk <type>
before creating or changing workspace objects. Run wk check --json at handoff
and before and after structural changes. Record authorized decisions, evidence and
next steps on the original card. Keep local settings, private material and checkouts out of Git.
```

Put stable rules at the root, local steps in task instructions and facts on the card. The host controls automatic instruction and skill loading. `wk` lists paths and summaries. People and hosts control execution permissions. Check authorization even if structural validation passes.

## Choosing a command

| Question | Current command | Scope |
| --- | --- | --- |
| Where am I? | `wk` | Guides and task summary for this location. Previews up to six entries, prioritizing primary domain, related domains and shared capabilities inside a task |
| Which domains, skills and tools are available? | `wk find`, `wk find survey`, `wk find --kind tool --json` | Visible `domain`, `skill` and `tool` entries across this workspace. Matches IDs or descriptions, including outside the current task |
| How do I record work and identify who is responsible? | `wk todo`, `wk workspace list --tree` | Record a [local Todo](#local-todos) and consult the tree for responsibilities |
| Which tasks involve research? | `wk task list --domain research` | Primary and related domains. Filter IDs or titles with `--query`. Select the archive with `--archived` |
| What was authorized? | `wk task show first-review` | Original card. Add `--handoff` for a summary. Check nested progress notes on the card itself |
| What repositories, workspaces and checks are registered? | `wk repo list`, `wk workspace list`, `wk check list` | Repository registrations, direct workspace links and check descriptions respectively |
| How do I author and validate entries? | `wk tool`, `wk check --json` | The type command provides conventions. The check validates the current workspace offline |

In the [editorial workspace](../examples/team-en), `wk find percentage` returns the verification skill and ratio tool. `wk find invitations` cannot match a word found only in the skill body. If a query comes up empty, try words from IDs or descriptions, browse by kind and use `--json` to check `incomplete` and `warnings`. Follow references or use local text search for document contents.

## Type specifications

Run the type command alone for offline reading, including outside a workspace. Both `--lang en` and `--json` work without scanning instances. The following pages are the authoring sources embedded in the CLI. The [workspace specification](workspace.md) defines check criteria.

[`wk workspace`](../crates/kit-core/src/workspace/spec.md) · [`wk context`](../crates/kit-core/src/context/spec.md) · [`wk domain`](../crates/kit-core/src/domain/spec.md) · [`wk skill`](../crates/kit-core/src/skill/spec.md) · [`wk tool`](../crates/kit-core/src/tool/spec.md) · [`wk task`](../crates/kit-core/src/task/spec.md) · [`wk repo`](../crates/kit-core/src/repo/spec.md) · [`wk todo`](../crates/kit-core/src/todo/spec.md)

Before adding an existing tool, check `wk find --kind tool` for overlap. Read the tool guide, create an authorized entry and verify it with `wk check --json` and `wk find`. Check permissions separately for documenting, installing and running the tool.

## Upgrading existing workspaces

Todos now live at `todo/<id>.md`. The old JSON files under `local/todo/` remain untouched. Kit does not read or migrate them. With user approval, copy selected details into the [Markdown format](../crates/kit-core/src/todo/spec.md), keeping original IDs for task references. Remove publication and synchronization steps and dependencies on the `published` field from older scripts and guides.

Replace the removed `wk guide` with the relevant type command. Local rules appear under `wk workspace` and `wk task`. The `wk task templates` command and template behavior have also been removed. An existing `templates/` is an ordinary directory. Kit leaves existing cards, instructions, attachments and directories intact. Organize them only with permission.

Extra guidance, attachments and directories are no longer generated. Keep team conventions in Context and specialist evidence in Domain. Use standard Skills for repeated workflows and Tools for independent operations. Choose workflows explicitly. With permission, write task-specific steps in its AGENTS.md. Keep each intact package in `skills/<name>/`. The host controls loading. Use the longest known whole prefix for optional domain association. Unknown prefixes remain discoverable. See [Agent Skills](workspace.md#agent-skills).

## Local Todos

Use `wk todo` for the [Todo conventions](../crates/kit-core/src/todo/spec.md). Each Todo lives in `todo/<id>.md` alongside the root `task/` directory. Record the request, progress and result there. Keep execution authority and evidence in the task card. Users and agents decide separately whether, with whom and how to share a file. Kit leaves ignore and tracking rules for `todo/` to the user.

Use a temporary copy of the [app workspace](../examples/organization/app-workspace). Replace ID with the ID returned by the first command. For a capture-only request, stop after that command.

```sh
wk todo new --title "Adjust client type size" --background "Large type clips the title" --expect "Show the full title" --repos client
wk todo list
wk todo show ID

# After explicit permission to create a task
wk todo promote ID --task title-size
wk task show title-size

# Record actual progress and verified results
wk todo update ID --progress "Fixed, awaiting acceptance"
wk todo update ID --status done --result "The full title fits at large type sizes"
wk todo list --archived
```

- `--target` records the responsible workspace ID, defaulting to this workspace. Choosing another ID adds the source ID to the header. All Todo operations stay in the selected workspace. Nothing is delivered to the target.
- `promote` creates a planned task here with the source ID and blank authorization, then marks the Todo in_progress. Repository keys must be registered here. If task creation succeeds but the Todo edit fails, verify the card before using `wk todo update ID --status in_progress`.
- `update` works without a task. Replace progress or result with `--progress` or `--result`. Empty values clear them. Updating or archiving a task leaves the Todo unchanged.
- The default list shows open and in_progress. Archiving by status keeps done and dismissed files in place. Use `wk todo list --status done` for an exact filter. Set open to reopen. Only use `wk todo remove ID` on explicit request. This removes the local file and preserves task cards.

### Inspect workspace responsibilities

`wk workspace list` lists direct links. Add `--tree` to follow verified directed `links` from here and see responsibilities and repository keys. The default depth is three hops. Set `--max-depth` from 0 to 8. The tree marks repeats, truncation, mismatches and unavailable peers. Repository registrations are leaves.

An optional single-line `description` in `workspace-kit.json` describes responsibilities. See the [app example](../examples/organization/app-workspace/workspace-kit.json). Older clients reject unknown fields. Upgrade participating clients before adding a description.

## Tasks

With permission, `wk task new order-refund --kind prd` creates only a planned TASK.md and handoff AGENTS.md. It grants no execution authority. Classification defaults to general. Valid custom values need no registration. Filter with `wk task list --kind prd`. The entry selector in `wk find --kind skill` is independent.

The following commands create a task and a child task. Both need explicit authorization. The last command previews the update.

```sh
wk task new export --kind dev
wk task new verify --kind research --parent export
wk task list --parent export --kind research
wk task show verify --handoff --json
wk task update verify --status active --next "Check sources" --dry-run
```

Within the task, omit its ID for show and update. Read the full card with `wk task show`. Check authorization and pass the last revision to `--if-match REV` when applying an update. Use an empty value to clear a reference. See `wk task update --help` for options and [tasks](workspace.md#tasks) for file formats.

Try a handoff. Ask the first session to record on the export card that the goal is to export orders to CSV, only planning is authorized and the next step is to confirm column names. Start a fresh session in `task/export/` and ask it to run `wk` and read the card. It should know the column names are undecided and coding is outside scope.

Archive with `wk task archive verify`, find it with `wk task list --archived` and restore with `wk task restore verify`. Before moving a task, relocate checkouts through Git and clear requirements with `--task-copies ""`. Kit checks hidden paths too. Nested workspaces, links, Git metadata (including bare repositories and separate Git directories) or unverifiable contents can block a move. Check `git worktree list` and `git status` before retrying.

### Continue on another machine

Use the same workspace and task IDs. For text-only work, share the reviewed card, guide and necessary materials. Version records are optional. The following assumes an active `export` task with registered repositories and permission to inspect local Git and write the record.

1. **Record progress.** Update TASK.md with scope, decisions, outstanding checks and the next step. Use Git in the code repositories and separately verify that the next person can obtain the commits. Uncommitted work, local-only commits and caches do not travel with the card.
2. **Record versions.** Preview with `wk task snapshot export --dry-run --json`, then run `wk task snapshot export --if-match REV` with the preview's `result.revision`. The ID is optional inside the task. This reads local Git without contacting a remote or changing the checkout. Each repository's first snapshot sets its baseline. Take one before editing to preserve a starting point. Refreshes retain the base for each unchanged key and identity. Uncommitted changes (including untracked files and changes in checked-out submodules), missing copies, unborn branches and identity mismatches stop the write and preserve the previous file.
3. **Share.** Review `git status --short --untracked-files=all`. Select the approved card, guide, version record, required parent cards and text materials. Review the staged changes before committing and pushing with Git. Keep attachments, databases, raw logs and private inputs in `local/`. Record retrieval instructions or missing prerequisites without credentials or machine paths.
4. **Resume.** Preserve existing edits before obtaining the workspace revision through Git. Read `wk task show export --handoff` and the original card. With permission compare using `wk repo status --task export`. Branches can advance, so use the full commit IDs. If a copy is missing, prepare the required checkout with Git when authorized and compare again. Preserve both sides of any conflict.
5. **Archive and restore.** The record moves with the directory. Read it offline with `wk task show export --archived --handoff`. Include the removal and addition together in a single commit for each move. Git does not relocate ignored material on other machines. If local files remain at the old path, verify ownership and obtain permission to relocate them before resolving a task directory collision. Never clean them up automatically.

## Repositories and checks

Register a repository with `wk repo add api example/api`. For an isolated checkout, run `wk task update export --repos api --task-copies api` and prepare the [required copy](workspace.md#sharing-and-isolation) separately. This command records the requirement only.

- `wk repo path api` locates a checkout. Stop if the required copy is missing. Use Git for cloning, worktrees, comparison, commits and pushes. Verify the branch and revision with `wk repo status --task export` before editing. Inside a task, list, path and status default to that task. Git checks the origin owner/repo suffix without authenticating the server. Upstream differences use local references.
- `wk repo remove api` drops the registration. Clear references in active and archived cards and local mappings first. An incomplete inventory blocks removal.
- `wk check --git` includes checkout verification. `wk check list` lists external checks. Only `wk check run NAME` executes a selected command from the workspace root. Review it first.

## Sharing an existing workspace

1. Verify identity and repository registrations. Use `wk workspace link notes ../notes` to link an initialized workspace and `wk workspace unlink notes` to remove the reference. A link imports no tasks, capabilities or permissions.
2. Existing ignore files are preserved. Before sharing, inventory old tasks and replace blanket exclusions with the same [local boundaries](../examples/minimal/.gitignore) in both areas. For local-only tasks ignore `/task/` and `/archive/`. Share both `AGENTS.md` and `TASK.md` plus required parent cards for shared tasks. Exclude private material and checkouts. Verify with `git check-ignore -v` and `git ls-files`. Ignore rules do not untrack existing files.
3. Update scripts for [JSON v2](client.md), run `wk check` in a fresh checkout and try a handoff.

## Versions and upgrades

- After initialization or task creation, an agent with network permission may run `wk update --check --json` once. It queries GitHub Latest without workspace data and times out after five seconds. Mention available upgrades and ignore lookup failures. Ordinary commands never query for updates.
- Query with `wk update --check [--json]`. A development build answers offline. A workspace root, an explicit false `--check`, or a combined check and major upgrade is a usage error. JSON is available only for the query.
- Run `wk update` only on request. It checks the official archive's SHA-256, contents and version before replacing only the executable. Major upgrades require approval after reviewing release notes and the `--major` flag. Downgrades are blocked. Install manually in read-only locations.
- A checksum detects corruption. An attacker replacing both the archive and the checksum could escape detection.
