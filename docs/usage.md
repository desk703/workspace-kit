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

Use `wk todo` to read the [Todo conventions](../crates/kit-core/src/todo/spec.md). A Todo captures a need and expected outcome. Publication, claiming, approval to create a task and execution are separate decisions. Drafts, lists, previews and routing work offline.

### Find the responsible workspace

An optional `workspace-routing.json` at the root describes responsibilities. See the [app example](../examples/organization/app-workspace/workspace-routing.json). Use `owns` to declare repository responsibility and `topics` for likely keywords. Repository registration alone indicates a reference.

```sh
wk workspace route "Adjust client type size" --repo orchard/client --json
wk workspace route "layout" --max-depth 2
```

Start here and follow verified directed links for three hops by default, at most eight. Cycles are deduplicated. Matching considers explicit ownership, topics, registrations, domains, workspace ID and description. Distance helps sort results. Inspect `via`, `reasons` and `warnings`. Ties, no matches, duplicate clones and incomplete searches withhold the recommendation. Routing never writes or implicitly selects a target. `wk workspace list` still lists direct links only.

### From discovery to completion

Set `WK_TODO_STORE` on both machines to the same trusted private Git repository, for example `https://github.com/ORG/private-inbox.git`. An absolute local bare repository path also works. Use Git credentials outside the URL. The repository may be empty. First publication creates a dedicated `wk-todos` branch. Only that branch receives shared records. Existing code branches and worktrees stay untouched. Repository readers can see the entire history across all folders. Separate trust groups require separate repositories.

Use private copies of the [Orchard example](../examples/organization/README.md). Substitute the ID, REV, CLAIM_REV and TASK_REV returned by the relevant operations. Confirm authorization for each step.

```sh
# Coordinator in company-root. Omitting --target selects this workspace
wk todo new --target orchard-app --title "Adjust client type size" --expect "Show full title at large sizes" --repos client --json
wk todo publish ID --dry-run --json
wk todo publish ID --if-match REV

# Recipient in app-workspace. Review the request and local guidance first
wk todo sync --pull
wk todo list --status open
wk todo show ID --json
wk todo claim ID --owner editor --if-match REV --json
wk todo promote ID --task title-size --if-match CLAIM_REV
wk task show title-size

# After authorized work and acceptance, keep details on the card and share approved results
wk task update title-size --status done --dry-run --json
wk task update title-size --status done --if-match TASK_REV
wk todo sync --push ID --result "Large type accepted" --evidence "review-12"

# Back in company-root
wk todo sync --pull
wk todo show ID
```

- `new` writes a private draft in `local/todo/`. Use repository keys from the target. Publication sends only the previewed Markdown to `<target workspace ID>/todo/<todo ID>.md`. Workspace names, origin paths, cards and attachments stay private by default.
- `claim` competes for a shared record. Only the winning clone can promote it or use `wk todo release ID --if-match REV` before creating the task. Use `wk todo dismiss ID --reason TEXT --if-match REV` for an open item that needs no action. Owner names are display labels. Access is controlled by the store.
- `promote` creates a `planned` task with the incoming request in the Goal and blank authorization. Check the user instructions and original card. After interrupted promotion inspect both sides and resume with the same task ID. Keep `local/` private to each clone. Confirm delivery or arrange handoff before discarding a temporary cloud checkout.
- `task update` stays offline. Completion appears as `pending` locally. Only `sync --push ID` rechecks the active or archived card and delivers completion, optionally with single-line result and evidence. After failure or a lost receipt inspect `sync --pull` and `show ID` first. Retry `sync --push ID` for undelivered results. If the card changed since the attempt, review it and supply the approved `--result` or `--evidence` again. On conflict inspect the shared record, local intent and binding. Never force-push.

### Without a target checkout

An administrator can maintain an optional `routes.json` at the shared branch root with allowed directed edges and responsibilities. This example lets the content team find the app team through the coordinator. Records contain no filesystem paths or credentials.

```json
{"workspaces":[{"workspaceId":"orchard"},{"workspaceId":"orchard-app","owns":["orchard/client"]}],"links":{"orchard-content":["orchard"],"orchard":["orchard-app"]}}
```

`wk todo sync --pull` refreshes this directory snapshot. Then `wk workspace route` can consult the matching store snapshot offline and return candidates without local roots. Review freshness and destination. First publication to a cached catalog target rechecks the catalog. If it changed, the draft stays local. Pull and review the destination again. A known target ID also works without a catalog or checkout. Promotion still happens inside the target workspace.
