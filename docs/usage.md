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

task/<id>/AGENTS.md                 Instructions for taking over this task
task/<id>/TASK.md                   Goal, authorization, status, evidence and next step
archive/<id>/                       Archived task folder, restore before updating

repos/<name>/                       Default checkout
task/<id>/repos/<name>/             Required task-specific checkout
workspace-kit.local.json            Local path mappings and exclusions
local/                              Machine data for this workspace
local/todo/                         Private drafts and cached published Todos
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
| Who should take this work? | `wk workspace list --tree`, `wk todo` | Review responsibilities and links, then follow the [handoff walkthrough](#cross-workspace-todos) |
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

Two breaking changes affect older instructions and scripts. Replace the removed `wk guide` with the relevant type command. Local rules appear under `wk workspace` and `wk task`. The `wk task templates` command and template behavior have also been removed. An existing `templates/` is an ordinary directory. Kit leaves existing cards, instructions, attachments and directories intact. Organize them only with permission.

Extra guidance, attachments and directories are no longer generated. Keep team conventions in Context and specialist evidence in Domain. Use standard Skills for repeated workflows and Tools for independent operations. Choose workflows explicitly. With permission, write task-specific steps in its AGENTS.md. Keep each intact package in `skills/<name>/`. The host controls loading. Use the longest known whole prefix for optional domain association. Unknown prefixes remain discoverable. See [Agent Skills](workspace.md#agent-skills).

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

## Repositories and checks

Register a repository with `wk repo add api example/api`. For an isolated checkout, run `wk task update export --repos api --task-copies api` and prepare the [required copy](workspace.md#sharing-and-isolation) separately. This command records the requirement only.

- `wk repo path api` locates a checkout. Stop if the required copy is missing. Use Git for cloning, worktrees, comparison, commits and pushes. Verify the branch and revision with `wk repo status --task export` before editing. Inside a task, list, path and status default to that task. Git checks the origin owner/repo suffix without authenticating the server. Upstream differences use local references.
- `wk repo remove api` drops the registration. Clear references in active and archived cards and local mappings first. An incomplete inventory blocks removal.
- `wk check --git` includes checkout verification. `wk check list` lists external checks. Only `wk check run NAME` executes a selected command from the workspace root. Review it first.

## Sharing an existing workspace

1. Verify identity and repository registrations. Use `wk workspace link notes ../notes` to link an initialized workspace and `wk workspace unlink notes` to remove the reference. A link imports no tasks, capabilities or permissions.
2. For local-only tasks ignore `/task/` and `/archive/`. Share both `AGENTS.md` and `TASK.md` plus required parent cards for shared tasks. Exclude private material and checkouts. Verify with `git check-ignore -v` and `git ls-files`. Ignore rules do not untrack existing files.
3. Update scripts for [JSON v2](client.md), run `wk check` in a fresh checkout and try a handoff.

## Versions and upgrades

- After initialization or task creation, an agent with network permission may run `wk update --check --json` once. It queries GitHub Latest without workspace data and times out after five seconds. Mention available upgrades and ignore lookup failures. Ordinary commands never query for updates.
- Query with `wk update --check [--json]`. A development build answers offline. A workspace root, an explicit false `--check`, or a combined check and major upgrade is a usage error. JSON is available only for the query.
- Run `wk update` only on request. It checks the official archive's SHA-256, contents and version before replacing only the executable. Major upgrades require approval after reviewing release notes and the `--major` flag. Downgrades are blocked. Install manually in read-only locations.
- A checksum detects corruption. An attacker replacing both the archive and the checksum could escape detection.

## Cross-workspace Todos

Use `wk todo` for the offline [Todo conventions](../crates/kit-core/src/todo/spec.md). The Todo holds a request and a shareable outcome. Keep detailed authorization, work and evidence in the local Task. A machine without that card can still report results.

### Choose a destination

`wk workspace list` lists direct links. Add `--tree` to follow verified directed `links` from here and see responsibilities and repository keys. The default depth is three hops. Set `--max-depth` from 0 to 8. The tree marks repeats, truncation, mismatches and unavailable peers. Repository registrations are leaves. The agent chooses the destination based on the intended outcome. A known ID works without a target checkout.

An optional single-line `description` in `workspace-kit.json` describes responsibilities. See the [app example](../examples/organization/app-workspace/workspace-kit.json). Older clients reject unknown fields. Upgrade participating clients before adding a description.

### From private draft to shared outcome

On both machines set `WK_TODO_STORE` to the same trusted private Git repository, such as `https://github.com/ORG/private-inbox.git`. Local tests can also use an absolute bare repository path. Use the local Git credential manager and keep credentials out of the URL. First publication creates the `wk-todos` branch even in an empty repository. Readers can see all files and history. Use separate repositories across trust boundaries.

Use private copies of the [orchard example](../examples/organization/README.md). Replace ID with the Todo ID from new. Obtain authorization for publication, task creation, execution and shared reports as appropriate.

```sh
# Sender in company-root
wk workspace list --tree --json
wk todo new --target orchard-app --title "Adjust client type size" --background "Large type clips the title" --expect "Show the full title" --repos client --json
wk todo publish ID --dry-run
wk todo publish ID

# Recipient in app-workspace, after reviewing the text and local guidance
wk todo sync
wk todo list
wk todo show ID
wk todo promote ID --task title-size
wk task show title-size

# Share progress. Report the outcome after execution, verification and local notes
wk todo update ID --progress "Fixed, awaiting acceptance"
wk task update title-size --status done
wk todo update ID --status done --result "Accepted in PR 12"

# Sender in company-root or another checkout of that workspace
wk todo sync
wk todo list --archived
wk todo show ID
```

- `new` writes to `local/todo/`. The destination defaults to the current workspace. Cross-workspace drafts include the source workspace ID. Use the destination's repository keys. Stop here for capture-only requests. Preview the destination, path and Markdown offline without invoking Git.
- Shared records live at `<target workspace ID>/todo/<Todo ID>.md`. Share only approved content. Promotion creates a planned task in the target with the source ID and blank authorization and marks the Todo in_progress. Another environment can create its own task. Local task IDs, cards and paths stay private.
- Promotion, updates and removal affect drafts locally and write published records directly to Git. Task updates and archiving stay offline. Replace the handoff note or outcome with `--progress` or `--result`. Empty values clear them. Reporting completion requires no access to the original card.
- `sync` refreshes incoming and outgoing records, reporting additions, changes, completions and removals. After Git failure inspect both sides and refresh before deciding how to proceed. If the task was created and publication failed, use `wk todo update ID --status in_progress` to report it without creating another card.

### Archiving and removal

The default list shows open and in_progress. Use `wk todo list --archived` for done and dismissed or `wk todo list --status done` for an exact status. Cancel with `wk todo update ID --status dismissed` and set the status to open to reopen. Archived Todos keep their original paths, separate from the task `archive/` directory.

There is no expiration or scheduled cleanup. Only run `wk todo remove ID` with explicit permission. It deletes the shared file if published. Other checkouts drop that cached record at the next sync. Git history and task cards remain.
