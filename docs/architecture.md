# Technical architecture

[简体中文](architecture.zh-CN.md) · [Decisions D1–D7](design.md) · [Check rules](workspace.md) · [Client contract](client.md) · [Development](development.md)

Workspace Kit operates on files in one selected workspace. A Rust client can call [kit-core](../crates/kit-core/src/lib.rs) directly. The library returns typed data, diagnostics and errors. [wk-cli](../crates/wk-cli/src/) parses arguments, selects a language, dispatches operations, renders text or JSON v2 and sets exit codes. `wk-release` holds shared release rules. `xtask` is maintainer tooling. Neither is needed to define a workspace type.

## Where a rule lives

```text
crates/kit-core/src/
  workspace/      mod.rs, init.rs, links.rs, tree.rs, workspace.*.txt
  context/        mod.rs
  domain/         mod.rs
  skill/          mod.rs
  tool/           mod.rs
  todo/           mod.rs, record.rs
  task/           mod.rs, card.rs, summary.rs, inventory.rs, lifecycle.rs, materials.rs, versions.rs, task.*.txt
  repo/           mod.rs
  scan.rs         discovery.rs   view.rs          validation.rs
  config.rs       registration.rs                 git.rs
  files.rs        files/{unix,windows}.rs         error.rs         language.rs
```

Each of the eight directories also owns `spec.md` and `spec.zh-CN.md`. These are the [authoring instructions](usage.md#type-specifications). [spec.rs](../crates/wk-cli/src/spec.rs) embeds the same Markdown for both output formats. A bare type command returns before workspace discovery, even with a root option. Help describes syntax. [Workspace conventions](workspace.md) define what Kit checks. The client contract defines the wire format. Root and task AGENTS files explain when to consult the original material.

| Owner | Responsibility and dependencies |
| --- | --- |
| Workspace | Discover the nearest marker, hold root and location identities, initialize files, resolve direct links and check workspace layout. Config reads shared and local settings. Registration serializes edits shared by links and repositories. |
| Context | Require a real shared directory. Documents are reached by path and reference. |
| Domain | Enumerate directory IDs and AGENTS entries, provide directory lookup and longest whole-prefix matching. |
| Skill | Recognize Agent Skills packages, parse YAML and infer an optional domain. The host loads the original package. |
| Tool | Enforce its own shared or domain naming rule. Reuse the small AGENTS description reader with Domain. |
| Todo | Read and write Markdown at `todo/<id>.md`, filter by status and use the task editor for promotion. |
| Task | Parse and edit cards, summarize handoff, filter inventories, validate references, create and move tasks, check material links. Archive uses the same card format. |
| Repo | Register external resources, locate mappings and select the required checkout. An unavailable task copy stops resolution. Git owns cloning, worktrees and history. |

The first seven are collaboration entities. Repo identifies an external dependency. Local isolates machine data at workspace and task scope. A capability is a discovery result for three types. No common object lifecycle is imposed on documents, packages and tasks.

## From a directory to a result

1. `Workspace::open` selects a root. `discover` starts at a location. Both use directory handles and check markers. `checked_config` detects a changed root, origin or configuration before subsequent operations. Path exclusions and workspace boundaries also apply to direct lookups.
2. `scan.rs` enumerates one level. Type modules choose the directory, valid names, entry file and association. `Workspace::catalog` combines candidates and problems. A directory without SKILL.md yields an access issue for that path. A readable file can still have malformed metadata. Keeping those states separate lets a check explain both failures.
3. `Workspace::view` follows applicable AGENTS paths and summarizes only the current active card. It lists up to twelve domain entries at the root or domain index. A task preview prioritizes its primary domain, related domains in order, then shared entries. Within a priority it alternates types, selecting up to six before reading descriptions. Truncation sets `moreCapabilities`. Access failures produce warnings. Startup does not enumerate sibling tasks, archive cards, private contents or linked workspaces.
4. `Workspace::find` searches visible IDs and descriptions by type across the selected workspace. It can return an ID without a usable description. Check issues before interpreting an empty result. The Skill module uses NFKC for comparison only. It detects collisions after scope and exclusion checks, preserving all visible paths. Known paths can be read directly. Task inventories, repository resolution and direct links have separate queries.

For example, `pdf-extract` is shared until a visible `pdf` domain provides an association. The longest matching domain wins. `common-` remains shared. No package is rewritten. Skill reads a delimited YAML header with a 1 MiB defensive limit, leaving resources alone. A malformed or oversized header produces a check warning and permits ID lookup. Domain and Tool keep their single-line description convention within 4 KiB. Discovery grants no authority to run anything.

## Checking and references

`wk check` calls `Workspace::check`. [validation.rs](../crates/kit-core/src/validation.rs) coordinates workspace, context, registry, catalog, task and direct link checks, then rechecks identity. It combines enumeration issues and per-type metadata problems into findings with a path, code and severity. Readable entries rejected during discovery remain available for independent checks. A Tool with an invalid prefix can still report an entry error or a description warning without becoming a search result. Type modules select the diagnostic and supply rule limits. The CLI localizes advice from typed findings. Skill and single-line description warnings share the JSON code `discovery.description`. Default checks are offline and read-only. Explicit `--git` adds local Git checks, including isolation of private paths. `check list` shows configured checks. Only an authorized `check run NAME` executes the selected command.

The referring type owns the constraint. Task checks repository keys against Repo, domain directories against Domain and parent chains across active and archived cards with cycle detection. Card parsing enforces the task-copy subset. A direct card read parses that card without walking the parent graph. Inventories can report invalid entries and signal protected omissions without exposing protected names or counts. Removing a repository requires complete active and archived inventories and no card reference or local mapping. An unrelated user directory cannot supply a reference.

## Writes and concurrency

- **Create.** `TaskEditor::create` acquires the workspace write lock and checks both task areas. `card::initial` uses the language, validated kind and explicit fields to produce a planned card. It grants no execution authority. Kind never selects a path or workflow. The editor reparses the card, validates references and exclusions, and stages TASK.md and AGENTS.md privately in the destination area. Before a no-replace rename it rechecks directory identity, configuration, archive vacancy, references, lock and staged entries. Failure cleanup only removes owned entries.
- **Update.** Preview and update share `plan`. Compare the optional expected revision against the original bytes, edit, enforce card and header limits, reparse and validate references. Preview returns the input revision without reserving it. Update holds `.wk-write.lock` and `.wk-update.lock`, checks the original bytes and mode again and atomically replaces the active card. Success returns the new revision. On conflict or an uncertain cleanup result, reread before retrying.
- **Version records.** [versions.rs](../crates/kit-core/src/task/versions.rs) uses Repo checkout selection. Explicit snapshots inspect local Git. A preview writes nothing. Writers hold the workspace lock, stage in the task directory and recheck commits, modifications, the card revision, previous file and directory identity before publishing one file. Git can still change in another process. Handoff summaries and default checks read only the version record. Repository status compares actual commits separately.
- **Archive and restore.** Check the whole source directory, including protected paths, links and Git stores. Reject declared task copies and occupied destinations. Move the directory without rewriting the card or copying across volumes. Existing instructions, attachments and revisions move with it.

[files.rs](../crates/kit-core/src/files.rs) centralizes bounded reads, exclusive files, staging and cleanup. Platform code handles identity, aliases, links or reparse points and rename semantics. Locks coordinate cooperating writers. Direct filesystem edits can bypass them. Review the original card and authorization even after a successful check.

## Extending the design

Put evidence in Context or Domain, reusable procedures in Skill and single operations in Tool. Link them explicitly. With authorization, record task-specific steps in its AGENTS.md. Existing workspaces need no data conversion. [Upgrade notes](usage.md#upgrading-existing-workspaces) explain which instructions and scripts need manual changes.

For a new rule, agree on the bilingual check rules first. Implement it with the owning type, reuse its parser or lookup in queries and writes, map diagnostics and localized advice, and update the two specifications, examples and coverage for missing, malformed, valid and protected inputs. Keep partial results useful and reject writes whose preconditions cannot be established. Follow [verification permissions](development.md) separately.

Revisit the entity set only when independent identity, references or collaboration boundaries cannot be expressed with existing files. Add a management verb when a repeated operation needs coordinated validation or atomic writes. Linear scans keep data current without an index. Consider indexing only after measuring a bottleneck and defining invalidation, exclusion and privacy behavior. Keep type dispatch explicit while the set is small.

## Workspace links and local Todos

The [tree](../crates/kit-core/src/workspace/tree.rs) follows directed links with verified identities on explicit request. Each node uses its own shared settings and local mappings. The default depth is three hops with a maximum of eight and a budget of 256 edges. Truncated nodes are marked. Clients choose a destination using descriptions and repository registrations.

[Todo operations](../crates/kit-core/src/todo/mod.rs) stay in the selected workspace. The first creation makes `todo/` if needed. The filename matches the ID in the YAML header. English or Chinese headings label background, expected outcome, progress and result. Writes use the workspace lock and a staging file in the same directory. Creation refuses to overwrite. Edits and removal recheck the original bytes and permissions.

Promotion creates a local task under the same lock and marks the Todo in progress. The two files are written separately. If the second write fails, verify the existing card before updating the Todo separately.
