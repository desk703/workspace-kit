# Workspace Kit design decisions

[简体中文](design.zh-CN.md) · [Core concepts](../README.md#core-concepts) · [Current layout and commands](usage.md) · [Workspace conventions](workspace.md) · [JSON v2](client.md)

**The six core entities are Workspace, Context, Domain, Skill, Tool and Task. Repo is a registered external resource.** All seven types should have a command that explains their conventions. Only Workspace, Task and Repo need management commands.

> **Implementation status**　This page records the target design and its rationale. The current CLI uses `wk guide <topic>` for authoring guidance. `wk find` covers Domain, Skill and Tool. Dedicated guidance commands such as `wk skill` are planned. See the [user guide](usage.md#choosing-a-command) for commands available today.

## D1 · Which types need commands

An agent chooses a command by intent. To learn how to write a Skill, use `wk skill` in the target design. To find existing methods, use `wk find --kind skill`. To use a particular method, read the returned `SKILL.md`. Agents reusing an existing method can go straight to the source and save the context that authoring guidance would consume.

| Type and responsibility | Planned guidance command | Management operations to keep | Rationale |
| --- | --- | --- | --- |
| Workspace sets the collaboration boundary | `wk workspace` | `init`, `list`, `link`, `unlink` | Initialization and linking require checks on workspace identity, paths and local mappings |
| Context holds shared knowledge | `wk context` | None | Agents read and edit documents by path without registering each one |
| Domain provides specialist decision criteria | `wk domain` | None | The domain guide organizes rules and evidence in ordinary files |
| Skill describes a reusable workflow | `wk skill` | None | Maintain a standard package directly. The host controls loading and activation |
| Tool explains a standalone operation | `wk tool` | None | Keep instructions with the tool. Use its native command with permission |
| Task records delivery and handoff | `wk task` | `list`, `show`, `new`, `update`, `archive`, `restore`, `templates` | Protect revisions, references and whole-directory moves |
| Repo identifies external source code | `wk repo` | `list`, `add`, `remove`, `path`, `status` | Workspace and task settings determine the correct checkout for edits |

**Guidance is read-only, offline and available outside a workspace.** With no subcommand, `wk <type>` explains how to use, create and find that type. It neither enumerates instances nor triggers actions. Add a management verb when it protects cross-file relationships, enforces a write condition or demonstrably prevents common errors. Reuse verbs and flags for comparable operations.

| Agent question | Target command | Response |
| --- | --- | --- |
| Where am I and how do I start? | `wk` | Location, current task, a preview of relevant entries and hints for discovery by type |
| What conventions govern this type? | `wk <type>` | Responsibilities, file conventions, discovery, operations, checks and a minimal example |
| What can I reuse here? | `wk find [QUERY] [--kind TYPE]` | Matching summaries and paths to original files |
| Which arguments does a command accept? | `wk help`, `wk --help`, `wk <type> --help`, `wk task update --help` | An overview or syntax and options for a specific command |
| Are the structure and references valid? | `wk check --json` | Severity, code, path and suggested repair |

`wk version` and `wk update` manage the program itself. Keep `Entity` and `Capability` as implementation terms. Omit `wk entity` and generic create, read, update and delete verbs for every type. Configuration belongs to Workspace. Template supplies starting files. Archive is a stage of the Task lifecycle. Local isolates runtime data for a workspace or task.

## D2 · How to find instances and check conventions

**Maintain a single definition for each type.** Cover its purpose, identity, location, structure, metadata and relationships. Explain discovery, available operations, checks and a minimal example. Use that definition for the short type guide and refer to the [workspace specification](workspace.md) for validation rules. Instance files hold the actual content.

The following paths and queries work today. Unless specified, the last column summarizes what configuration loading or the default `wk check` can verify.

| Type | Identity and primary files | How to find instances | Verifiable constraints |
| --- | --- | --- | --- |
| Workspace | Physical root and ID in `workspace-kit.json`, root `AGENTS.md` | `wk` locates the workspace. `wk workspace list` lists direct links | The minimal marker has `schemaVersion`, `id` and `name`. Check the root guide, linked identities and mappings |
| Context | The workspace’s `context/` collection, with documents referenced by relative path | Follow the root guide, optional `context/AGENTS.md` or document references | A real directory is required. Documents need no individual ID or description |
| Domain | `domains/<id>/AGENTS.md` | `wk find --kind domain` or a task’s primary and related domains | Directory ID, entry file, `description` and domain references from tasks |
| Skill | `skills/<id>/SKILL.md` and package resources | `wk find --kind skill` or a domain guide | Current checks cover the entry, description and domain prefix. An explicit name mismatch warns. See D3 for compatibility gaps |
| Tool | `tools/<id>/AGENTS.md` | `wk find --kind tool` or a reference from a Skill | Entry, description and domain prefix. Confirm dependencies, risks and permission to execute separately |
| Task | `task/<id>/TASK.md` holds facts. Adjacent `AGENTS.md` gives handoff instructions | `wk` identifies the current task, `wk task list` selects candidates, `wk task show <id>` reads the card | IDs are unique across active and archived tasks. Check headers, parent chains, domains and repository references. Updates support revision guards |
| Repo | A registered name maps to `owner/repo`. Checkouts use `repos/<name>/`, local mappings or `task/<id>/repos/<name>/` | `wk repo list` lists registrations. `wk repo path <name>` locates a copy | Check declarations and mappings. With permission to invoke Git, verify checkouts via `wk repo status` or `wk check --git` |

### Discovery scope

- **Start at the current location.** Inside a task, `wk` reads only its card and previews up to six entries, prioritizing the primary domain, related domains and shared capabilities. Without a current task, leave the choice open. Confirm facts and scope against the original card and user instructions.
- **Expand when the preview falls short.** Keep `find` for discovery by type, ID or description. Queries can reach beyond the task’s domains within the current workspace’s visible entries. Read a known path directly. Use local text search for document contents and omit a synonymous `search` command.
- **Set scope by type.** Today, use `wk task list --domain research` to select tasks by domain. `wk find --kind task`, `wk find --kind repo` and `wk find --domain research` are possible extensions. Expand scope only on explicit selection. Keep unrelated cards, archives, local data and linked workspaces out of default queries. Treat domain relationships separately from text matches.

Each type defines enumeration, identification, description extraction, visibility and relationships. `find` shares filtering, ranking and limits across types and returns a kind, ID, description and entry path. Distinguish display limits from incomplete queries due to access failures. When a query returns nothing, check `incomplete` and `warnings` in the `--json` response before changing terms, filtering by type or following references.

### Three paths through the workspace

1. **Reuse a method.** In the [editorial task](../examples/team-en/task/first-review), run `wk` and check the original card. For survey verification, read the research guide. If the preview misses the method, `wk find percentage` finds [research-verify](../examples/team-en/skills/research-verify/SKILL.md) and [common-ratio](../examples/team-en/tools/common-ratio/AGENTS.md). Read relevant instructions and original survey data. Discovering a tool grants no permission to run it.
2. **Add a Skill.** Check for duplicates with `wk find --kind skill`. The planned entry point is `wk skill`. Use `wk guide skill` today. With authorization, write the package under `skills/<id>/`, check structure with `wk check --json` and confirm discovery via `wk find <id> --kind skill`. Assess the method itself by reviewing its contents.
3. **Resume a task.** Run `wk` in the task directory and read `TASK.md` for the goal, authorization, progress and next step. Stop there for a status question. If authorized to proceed, find further material as needed. Preview an update by adding `--dry-run` to `wk task update`, submit with `--if-match REV` and reread the card. On a revision conflict, inspect intervening changes first.

## D3 · Full Agent Skills compatibility

The goal is one intact [Agent Skills](https://agentskills.io/specification) package per skill under the visible root directory `skills/<name>/`, with `SKILL.md`, scripts, references and assets. Kit handles discovery and workspace associations. The host decides whether to load and activate a skill automatically. Root visibility alone gives no guarantee of host recognition.

**Current gap.** The standard requires `name` and `description`. The name matches the directory and has a 64-character limit. The current implementation accepts missing names, permits underscores and up to 80 characters in generic IDs, and extracts single-line descriptions from a header within the first 4096 bytes. A valid `pdf-extract` package triggers `capability.unknown-domain` without a `pdf` domain. Passing `wk check` and conforming to Agent Skills are independent judgments.

**Migration.** Make domain association optional workspace information. Keep known prefixes convenient and let imported packages retain their names. Mapping syntax and ambiguity handling remain open. Account for existing names, misspelled domain references and current Tool checks.

## D4 · Repo selects a checkout and Git manages versions

A repository can have a shared checkout, local mapping and task-specific worktree. The task card selects the required copy. Stop if that copy is missing. Never substitute a shared checkout. `path` only locates a copy. See the [user guide](usage.md#repositories-and-checks) for the scope of `status`.

Keep registration, reference protection and checkout resolution. Use Git directly to clone, create worktrees, compare, commit and push. Revisit this boundary when a new cross-repository constraint requires Kit support.

## D5 · Extend the workspace and use templates for starting files

For architecture decisions, keep the deliberation on the task card. Store lasting evidence in `domains/architecture/decisions/` and link it from the domain guide. Capture recurring review steps in a Skill and starter files in `templates/task/decision/`. A team can do this today. Individual decisions do not automatically become `find` entries.

- **Today.** `wk task templates` lists or previews templates. `wk task new --kind dev` selects by task kind. Workspace templates can override built-ins of the same kind. Changing a template leaves existing cards intact.
- **Repeated initialization.** When a business type needs multiple starting points, separate type from template selection. If another type needs repeatable setup, first consider templates under that type. Defer `wk template`.
- **Independent identity, discovery, typed references or validation.** First evaluate workspace declarations for directories, entry files and discovery fields. Current configuration rejects unknown fields such as `extensions`. Keep discovery offline and read-only, without executing extension scripts. Link another Workspace when a team needs an independent collaboration boundary.

## D6 · Root instructions, type guidance and enforcement

The [current root example](usage.md#writing-the-root-agentsmd) teaches stable concepts, how to start and when to stop. `wk` provides changing lists. The following **post-migration example** is for design review. The current initialization template stays unchanged.

```markdown
Start with wk. Workspace sets scope, Context holds shared conventions, Domain gives
criteria, Skill explains workflows, Tool describes operations, Task records delivery
and authorization, and Repo locates code.
Inside a task, read TASK.md first. Never select work by default. Keep advice and reviews read-only.
Find entries with wk find or the relevant list command. Read original files by path.
Before editing, use wk <type> for conventions and --help for syntax. Confirm permission before creating
tasks, running tools or expanding scope. Use wk check after structural changes.
```

**How constraints work.** Root instructions tell the agent when to consult a convention. Type guides provide minimal examples and checks. Instance files supply the evidence. `wk check` reports verifiable structure and reference issues. Write commands enforce their own preconditions at commit time. Direct file edits bypass those write protections. Hosting and permissions determine which instructions load and which actions can run. People and agents assess the business conclusions.

For example, when registering `proofcount`, a missing `tools/proofcount/AGENTS.md` causes a `discovery.guide` error. A missing description causes a `discovery.description` warning and leaves the entry discoverable by ID. Even when both checks pass, permission to document the tool ends after writing and checking the instructions. Leave installation and execution for separate approval.

**Migration decision.** Let the type name alone open its guide. Move `wk guide skill` to `wk skill` and `wk guide task` to `wk task`. Split local storage guidance between Workspace and Task. Keep task templates under Task and checkout selection under Repo. Retire the earlier proposal for long-form `wk help <topic>` pages. Omit a second `wk skill guide` route. Keep `--help` focused on syntax.

During migration, serve both routes from the same content. Preserve offline access outside workspaces, both languages and JSON v2 support. Update startup hints, initialization templates and user guides, and provide compatibility for old `AGENTS.md` files and clients before retiring standalone `guide`. The current CLI still uses `wk guide`.

## When to reconsider

Keep IDs D1–D6. Record new evidence and alternatives under the relevant decision when scope, mistakes or discovery quality change. The following evaluation plan has no four-group results yet. Run it only for changes to code affecting agent behavior and only after explicit user approval for that evaluation under the [development policy](development.md#how-to-verify).

- **Discovery quality.** [PD-06](../tests/agent-cases.md) adds 50 formatting skills to the primary domain. In the Chinese fixture, “分母” matches both relevant entries while “比例” matches neither. Fix the candidates and relevant items. Record recall and precision at K, rank of the first relevant item and output length. Evaluate descriptions, aliases and ranking separately. Include tasks that depend on several capabilities from the same domain.
- **Context cost.** Pair current and target CLIs with both current and shorter root instructions for four groups. Hold the requests, model and settings constant. Change one CLI behavior per comparison. Compare completion, evidence quality and authorization violations first. Among successful in-scope runs, compare input tokens, calls, irrelevant reads and error recovery. Separate host-provided context, previews and deliberate reads. Character counts measure output length only.
