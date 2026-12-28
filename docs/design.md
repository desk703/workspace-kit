# Workspace Kit design decisions

[简体中文](design.zh-CN.md) · [Core concepts](../README.md#core-concepts) · [Current layout and commands](usage.md) · [Development and verification](development.md)

**Let the next agent find the right evidence with few reads and continue within scope.** Local, readable files preserve the work. Kit locates them, resolves relationships and enforces verifiable constraints. Agents read the evidence and exercise judgment. Git handles history and sharing.

This record explains choices and when to revisit them. **Proposals and candidates describe future options.** The [Chinese specification](workspace.zh-CN.md) governs current checks. [JSON v2](client.md) defines client behavior. When superseding a decision, keep its ID and link to the new evidence and replacement.

## Implementation review

| Topic | Current behavior | Decision |
| --- | --- | --- |
| D1 Objects and commands | `kit-core` handles objects and `wk-cli` exposes commands and views | Keep the CLI small. Share discovery metadata and add operations where they provide value |
| D2 Discovery | `wk` selects a view by location. `find` queries three kinds of entries | Keep the name `find`. Evaluate ranking and explicit queries across more types |
| D3 Skills | Root `skills/` is visible and Kit checks IDs, prefixes and descriptions | Keep the location. Aim for full Agent Skills compatibility and remove extra naming barriers |
| D4 Repositories | `repo` registers, locates and verifies checkouts | Keep task-specific selection and use Git for version control |
| D5 Templates and extensions | Custom templates apply only to tasks. Unknown configuration fields are rejected | Keep task templates. Extend with files and references first, then consider more templates |
| D6 Startup and guidance | `AGENTS.md`, `--help` and offline `guide` serve distinct needs | Shorten command help. Consider retiring the standalone `guide` entry only after a compatible migration |

## D1 · Model each object and expose operations selectively

The [six concepts](../README.md#core-concepts) cover collaboration boundaries, shared knowledge, specialist judgment, methods, operations and delivery. Configuration describes a workspace, templates prepare starting files, archives retain tasks and local directories isolate runtime material. Keep `Entity` and `Capability` as implementation vocabulary.

**Command responsibilities.** Use `wk` for location, `find` for discovery, help and guides for explanation, and `check` for validation. Retain three specialized groups. `workspace` manages identity and links, `task` manages the task lifecycle and `repo` manages registrations and checkout selection. Keep version checks and upgrades separate.

**Internal design direction.** Each kind determines how to enumerate entries, identify them, extract descriptions, check visibility and resolve relationships. The common query handles filters, ranking, limits and incomplete results. A stable kind, ID, description and entry path let an agent select the next source. The physical root still distinguishes different copies.

**When to add a command.** Require a concrete benefit such as resolving references across files, enforcing a write condition or reducing a frequent mistake demonstrated in evaluations. Task updates need reference and revision checks. An agent can read `SKILL.md` directly at the returned path. Defer generic `wk entity` management and full create, read, update and delete commands for every kind. Reuse verbs and flag meanings across comparable operations.

## D2 · Locate work first, then discover relevant entries

Inside a task, `wk` reads only that card and prioritizes the primary domain, related domains and shared capabilities in the preview. `wk find` matches substrings in IDs or descriptions across the current workspace, including outside the task’s domains. Today `--kind` accepts `domain`, `skill` and `tool`. Tasks, templates, repositories and links have [separate queries](usage.md#choosing-a-command).

Keep `find` for object discovery. Use local text search for document contents. Defer a synonymous `search` command. Introduce additional kinds through explicit scope, protecting unrelated cards, archives, local materials and linked workspaces. Keep text matches distinct from domain relationships. A card can involve research even if the word never occurs in its title. Distinguish additional matches beyond a display limit from incomplete results caused by invalid or inaccessible entries.

**Reproducible example.** [PD-06](../tests/agent-cases.md) adds 50 formatting skills to the primary domain. The six-item preview leaves out the verification skill and the shared ratio tool. In the Chinese fixture, “分母” matches both while “比例” matches neither. Test reserving space for related domains and shared operations separately from improving descriptions or introducing aliases. Include cases requiring several capabilities from the primary domain. If ranking changes, preserve a fixture that still requires discovery beyond the preview.

## D3 · Keep one authoritative package per Skill

The goal is to place an intact [Agent Skills](https://agentskills.io/specification) package under `skills/<name>/` with its `SKILL.md`, scripts, references and assets. Hosts control loading and activation. Kit discovers entries and associates them with domains. Maintain one authoritative copy. Discovering an entry grants no permission to execute scripts.

**Current gap.** The standard requires `name` and `description`. The name matches the directory and has a 64-character limit. v2 accepts missing names, permits underscores and up to 80 characters in generic IDs, and extracts single-line descriptions from a header within the first 4096 bytes. A valid `pdf-extract` package triggers `capability.unknown-domain` without a `pdf` domain. Passing `wk check` and conforming to Agent Skills are independent judgments.

**Direction.** Make domain association optional workspace information. Keep known prefixes convenient and allow standard packages to retain their names. Mapping syntax and ambiguity handling remain open. Before changing validation, test standard packages, existing names, misspelled domain references and current Tool checks together to avoid silently losing diagnostics.

## D4 · Kit selects a checkout and Git manages versions

A single repository can have a shared checkout, local mapping and task-specific worktree. Git tracks branches and commits. The task card selects the required copy. Keep `add`, `remove`, `list`, `path` and `status` under `wk repo` for registration, references, resolution and verification. Stop if a required copy is missing. Never substitute a shared checkout. `path` only locates a copy. See the [user guide](usage.md#repositories-and-checks) for the scope of `status`.

Use Git directly to clone, create worktrees, compare, commit and push. Revisit this boundary when a new cross-repository constraint requires Kit support.

## D5 · Use templates for starting files and extend within the workspace

For architecture decisions, keep the deliberation on the task card. Store lasting evidence in `domains/architecture/decisions/` and link it from the domain guide. Capture recurring review steps in a Skill and starter files in `templates/task/decision/`. A team can do this today. Individual decisions do not automatically become `find` entries.

- **Today.** `wk task new --kind dev` selects a template by task kind. A workspace template can override a built-in of the same kind. Changing a template leaves existing cards intact.
- **When one kind needs several starting points.** Separate business type from template selection while preserving the existing default. Extend templates to other kinds when repeated setup justifies it. Defer a separate template command group.
- **When records need stable IDs, discovery, typed references or validation.** First evaluate workspace declarations of directories, entries and discovery fields. v2 has no such configuration and rejects `extensions`. Keep discovery offline and read-only, without executing extension scripts. Link a separate workspace when the team needs an independent collaboration boundary.

## D6 · Teach stable rules once and load detail on demand

The [root guide example](usage.md#writing-the-root-agentsmd) explains concepts, where to start, how to find original sources and when to stop. `wk` provides the changing inventory. Task instructions explain how to resume and `TASK.md` holds the facts. Confirm authorization with the user, host and original card. Kit’s write protections cover operations through Kit.

Today `--help` describes syntax and `wk guide skill` provides authoring guidance. A **candidate** would limit each command’s help to its own options and serve the same full page through `wk help <topic>`. Currently `wk help skill` shows general help only. Preserve offline access outside a workspace, both languages, old `AGENTS.md` references and JSON clients during migration. Verify both routes before evaluating retirement of the standalone `guide` entry. Documentation can be consolidated independently.

## When to reconsider

Use the [existing acceptance cases](../tests/agent-cases.md) as a baseline. Fix fixtures, candidate sets and expected relevant entries. Record recall and precision at K, rank of the first relevant result and output length. Then repeat the same requests in independent sessions with the same model and settings. Pair current and candidate CLIs with both current and shorter root instructions for four groups. Vary one CLI behavior at a time.

Compare completion, use of correct evidence and authorization violations first. Among successful in-scope runs, compare input tokens, calls, irrelevant reads and error recovery. Distinguish host-provided context, CLI previews and deliberate reads. Character counts measure output length only. This evaluation plan has no four-group results yet.
