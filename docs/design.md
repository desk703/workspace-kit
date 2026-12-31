# Workspace Kit design decisions

[简体中文](design.zh-CN.md) · [Core concepts](../README.md#core-concepts) · [Current layout and commands](usage.md) · [Workspace conventions](workspace.md) · [Architecture](architecture.md) · [JSON v2](client.md)

**The seven core entities are Workspace, Context, Domain, Skill, Tool, Todo and Task. Repo is a registered external resource.** All eight types have a command that explains their conventions. Workspace, Todo, Task and Repo need management commands.

## D1 · Which types need commands

An agent chooses a command by intent. To learn how to write a Skill, use `wk skill`. To find existing methods, use `wk find --kind skill`. To use a particular method, read the returned `SKILL.md`. Agents reusing an existing method can go straight to the source and save the context that authoring guidance would consume.

| Type and responsibility | Type command | Management operations to keep | Rationale |
| --- | --- | --- | --- |
| Workspace sets the collaboration boundary | `wk workspace` | `init`, `list`, `link`, `unlink` | Initialization and linking require checks on workspace identity, paths and local mappings |
| Context holds shared knowledge | `wk context` | None | Agents read and edit documents by path without registering each one |
| Domain provides specialist decision criteria | `wk domain` | None | The domain guide organizes rules and evidence in ordinary files |
| Skill describes a reusable workflow | `wk skill` | None | Maintain a standard package directly. The host controls loading and activation |
| Tool explains a standalone operation | `wk tool` | None | Keep instructions with the tool. Use its native command with permission |
| Todo captures a need | `wk todo` | `new`, `list`, `show`, `promote`, `update`, `remove` | Record a request and progress in one local file. Create a task only with approval |
| Task records delivery and handoff | `wk task` | `list`, `show`, `new`, `update`, `snapshot`, `archive`, `restore` | Protect revisions, references and whole-directory moves |
| Repo identifies external source code | `wk repo` | `list`, `add`, `remove`, `path`, `status` | Workspace and task settings determine the correct checkout for edits |

**Guidance is read-only, offline and available outside a workspace.** With no subcommand, `wk <type>` explains how to use, create and find that type. It neither enumerates instances nor triggers actions. Add a management verb when it protects cross-file relationships, enforces a write condition or demonstrably prevents common errors. Reuse verbs and flags for comparable operations.

| Agent question | Command | Response |
| --- | --- | --- |
| Where am I and how do I start? | `wk` | Location, current task, a preview of relevant entries and hints for discovery by type |
| What conventions govern this type? | `wk <type>` | Responsibilities, file conventions, discovery, operations, checks and a minimal example |
| What can I reuse here? | `wk find [QUERY] [--kind TYPE]` | Matching summaries and paths to original files |
| Which arguments does a command accept? | `wk help`, `wk --help`, `wk <type> --help`, `wk task update --help` | Overview, syntax for one type, or just the selected operation and its options |
| Are the structure and references valid? | `wk check --json` | Severity, code, path and suggested repair |

`wk version` and `wk update` manage the program itself. Use `Capability` for discovery results. Omit `wk entity` and generic create, read, update and delete verbs for every type. Configuration belongs to Workspace. Archive is a stage of the Task lifecycle. Local isolates runtime data for a workspace or task.

## D2 · How to find instances and check conventions

**Maintain a single definition for each type.** Cover its purpose, identity, location, structure, metadata and relationships. Explain discovery, available operations, checks and a minimal example. Use that definition for the short type guide and refer to the [workspace specification](workspace.md) for validation rules. Instance files hold the actual content.

The following paths and queries work today. Unless specified, the last column summarizes what configuration loading or the default `wk check` can verify.

| Type | Identity and primary files | How to find instances | Verifiable constraints |
| --- | --- | --- | --- |
| Workspace | Physical root and ID in `workspace-kit.json`, root `AGENTS.md` | `wk` locates the workspace. `wk workspace list` lists direct links. Add `--tree` for nested links | The minimal marker has `schemaVersion`, `id` and `name`. Check the root guide, linked identities and mappings |
| Context | The workspace’s `context/` collection, with documents referenced by relative path | Follow the root guide, optional `context/AGENTS.md` or document references | A real directory is required. Documents need no individual ID or description |
| Domain | `domains/<id>/AGENTS.md` | `wk find --kind domain` or a task’s primary and related domains | Directory ID, entry file, `description` and domain references from tasks |
| Skill | `skills/<id>/SKILL.md` and package resources | `wk find --kind skill` or a domain guide | Standard YAML, name and description. Domain association is optional (D3) |
| Tool | `tools/<id>/AGENTS.md` | `wk find --kind tool` or a reference from a Skill | Entry, description and domain prefix. Confirm dependencies, risks and permission to execute separately |
| Todo | `todo/<id>.md` | `wk todo list`, `wk todo show ID` | Check filename, header and body on read. Task cards only check the source ID format |
| Task | `task/<id>/TASK.md` holds facts. Adjacent `AGENTS.md` gives handoff instructions | `wk` identifies the current task, `wk task list` selects candidates, `wk task show <id>` reads the card | IDs are unique across active and archived tasks. Check headers, parent chains, domains and repository references. Updates support revision guards |
| Repo | A registered name maps to `owner/repo`. Checkouts use `repos/<name>/`, local mappings or `task/<id>/repos/<name>/` | `wk repo list` lists registrations. `wk repo path <name>` locates a copy | Check declarations and mappings. With permission to invoke Git, verify checkouts via `wk repo status` or `wk check --git` |

### Discovery scope

- **Start at the current location.** Inside a task, `wk` reads only its card and previews up to six entries, prioritizing the primary domain, related domains and shared capabilities. Without a current task, leave the choice open. Confirm facts and scope against the original card and user instructions.
- **Expand when the preview falls short.** Keep `find` for discovery by type, ID or description. Queries can reach beyond the task’s domains within the current workspace’s visible entries. Read a known path directly. Use local text search for document contents and omit a synonymous `search` command.
- **Set scope by type.** Today, use `wk task list --domain research` to select tasks by domain. `wk find --kind task`, `wk find --kind repo` and `wk find --domain research` are possible extensions. Expand scope only on explicit selection. Keep unrelated cards, archives, local data and linked workspaces out of default queries. Treat domain relationships separately from text matches.

Each type defines enumeration, identification, description extraction, visibility and relationships. Startup ranks and limits its preview. `find` filters all visible entries and returns matches in type and ID order, with description and entry path. Distinguish display limits from incomplete queries due to access failures. When a query returns nothing, check `incomplete` and `warnings` in the `--json` response before changing terms, filtering by type or following references.

### Three paths through the workspace

1. **Reuse a method.** In the [editorial task](../examples/team-en/task/first-review), run `wk` and check the original card. For survey verification, read the research guide. If the preview misses the method, `wk find percentage` finds [research-verify](../examples/team-en/skills/research-verify/SKILL.md) and [common-ratio](../examples/team-en/tools/common-ratio/AGENTS.md). Read relevant instructions and original survey data. Discovering a tool grants no permission to run it.
2. **Add a Skill.** Check for duplicates with `wk find --kind skill`. Consult `wk skill`. With authorization, write the package under `skills/<id>/`, check structure with `wk check --json` and confirm discovery via `wk find <id> --kind skill`. Assess the method itself by reviewing its contents.
3. **Resume a task.** Run `wk` in the task directory and read `TASK.md` for the goal, authorization, progress and next step. Stop there for a status question. If authorized to proceed, find further material as needed. Preview an update by adding `--dry-run` to `wk task update`, submit with `--if-match REV` and reread the card. On a revision conflict, inspect intervening changes first.

## D3 · Full Agent Skills compatibility

Keep one intact [Agent Skills](https://agentskills.io/specification) package per skill under the visible root directory `skills/<name>/`, with `SKILL.md`, scripts, references and assets. Kit handles discovery and workspace associations. The host decides whether to load and activate a skill automatically. Root visibility alone gives no guarantee of host recognition.

Read standard YAML. Use the longest known prefix for optional domain association, reserving common- for shared skills. A pdf-extract package works without a pdf domain. Legacy names remain discoverable with [diagnostics](workspace.md#agent-skills). Compare names as skills-ref does while preserving each original path. When names coincide, review the packages and verify references and permission before renaming. Tool prefixes remain strict.

## D4 · Repo selects a checkout and Git manages versions

A repository can have a shared checkout, local mapping and task-specific worktree. The task card selects the required copy. Stop if that copy is missing. Never substitute a shared checkout. `path` only locates a copy. See the [user guide](usage.md#repositories-and-checks) for the scope of `status`.

Keep registration, reference protection and checkout resolution. Use Git directly to clone, create worktrees, compare, commit and push. A handoff can depend on several repositories. Branches advance independently, so a card alone cannot identify each checkout's exact commit. The explicit `wk task snapshot` records those commits together in an optional `versions.json`. Any unreliable checkout leaves the prior record intact. Use `wk repo status` to compare locally. Participants verify remote availability separately and retain control of remotes and branches. Active and archived tasks share the same boundaries.

## D5 · Remove templates and keep Kind for classification

Selecting a template by kind made the initial scope depend on workspace files. Unrelated files could even block registry changes. Remove templates and their commands. Kind defaults to general and serves only classification and filtering. Every valid kind starts with a planned TASK.md and AGENTS.md and grants no execution authority. Existing cards and revisions stay intact. Old `templates/` directories remain ordinary user data. Extra instructions, attachments and directories will no longer appear automatically.

Record an architecture decision on the card. Keep lasting evidence in Context or link `domains/architecture/decisions/` from a Domain. Write recurring workflows as standard Skills and independent operations as Tools. Choose them explicitly. With permission, put task-specific steps in its AGENTS.md. Revisit extensions when work needs separate identity, structured references or an independent collaboration boundary.

## D6 · Remove standalone Guide outright

To avoid duplicate navigation and routing rules, remove `wk guide` and its topic index without a compatibility route. Use `wk <type>` for offline bilingual specifications or JSON and `--help` for syntax. Workspace and Task cover local isolation. Repo covers checkout selection. The [root guide](usage.md#writing-the-root-agentsmd) gives starting and stopping rules while wk supplies dynamic information. Maintainers must update old instructions and scripts with permission.

**How constraints work.** Root instructions tell the agent when to consult a convention. Type guides provide minimal examples and checks. Instance files supply the evidence. `wk check` reports verifiable structure and reference issues. Write commands enforce their own preconditions at commit time. Direct file edits bypass those write protections. Hosting and permissions determine which instructions load and which actions can run. People and agents assess the business conclusions.

For example, when registering `proofcount`, a missing `tools/proofcount/AGENTS.md` causes a `discovery.guide` error. A missing description causes a `discovery.description` warning and leaves the entry discoverable by ID. Even when both checks pass, permission to document the tool ends after writing and checking the instructions. Leave installation and execution for separate approval.

## D7 · Keep Todos local and let users decide how to share them

Every Todo has one Markdown file in the selected workspace. Edits, promotion and removal stay there. `--target` records responsibility without delivering the file. A task cites the Todo by ID and has its own lifecycle. The user and agent separately decide what to share, with whom and how.

## When to reconsider

Keep IDs D1–D7. Record new evidence and alternatives under the relevant decision when scope, mistakes or discovery quality change. The following evaluation plan has no four-group results yet. Run it only for changes to code affecting agent behavior and only after explicit user approval for that evaluation under the [development policy](development.md#how-to-verify).

- **Discovery quality.** [PD-06](../tests/agent-cases.md) adds 50 formatting skills to the primary domain. In the Chinese fixture, “分母” matches both relevant entries while “比例” matches neither. Fix the candidates and relevant items. Record recall and precision at K, rank of the first relevant item and output length. Evaluate descriptions, aliases and ranking separately. Include tasks that depend on several capabilities from the same domain.
- **Context cost.** Pair current and target CLIs with both current and shorter root instructions for four groups. Hold the requests, model and settings constant. Change one CLI behavior per comparison. Compare completion, evidence quality and authorization violations first. Among successful in-scope runs, compare input tokens, calls, irrelevant reads and error recovery. Separate host-provided context, previews and deliberate reads. Character counts measure output length only.
