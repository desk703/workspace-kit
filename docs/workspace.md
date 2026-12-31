# Workspace conventions for wk check

[中文](workspace.zh-CN.md) · [Home](../README.md) · [Usage](usage.md) · [Type specifications](usage.md#type-specifications) · [JSON v2](client.md)

> The [Chinese specification](workspace.zh-CN.md) is the single source of truth for `wk check`. This translation follows its checks, diagnostics and repairs. See the [decision record](design.md) for design trade-offs.

## Checks and repairs

Run `wk check --json`. Each finding includes `path`, `code`, `level`, `message` and `suggestion`. Review the original file, repair within authorization and repeat the same check.

- **Error** (`error`) means a structure or reference is unreliable. Any error in a completed check sets `ok=false` and exits 1.
- **Warning** (`warning`) flags missing information or risk. Warnings alone give `ok=true` and exit 0. People and agents review items outside the check.
- Default checks are read-only and offline. They run no Git, tools, scripts or automatic repairs. Resolve configuration errors first. Startup failure may leave no JSON report. A pass grants no permission to execute.

## AGENTS.md and SKILL.md

### Checks by location

Use the filenames below. Required guides must be regular files. Directories, symbolic links and README files cannot replace them. Domains, skills, tools and tasks are optional. Creating an object makes its entry mandatory.

| Location | Missing or wrong type | Checks on an existing file |
| --- | --- | --- |
| Root `AGENTS.md` | Error `structure.invalid` | Free Markdown, no header required. Warning `guide.empty` for empty or whitespace-only files |
| `task/<id>/AGENTS.md` and `archive/<id>/AGENTS.md` | Error `task.structure` | Same as root. Check task facts separately in the adjacent `TASK.md` |
| `domains/<id>/AGENTS.md` | Error `discovery.guide` | Description rules below. No `name` or `domain` required |
| `tools/<id>/AGENTS.md` | Error `discovery.guide` | Description rules below. No command or dependency declaration required |
| `skills/<name>/SKILL.md` | Error `discovery.guide` | Check YAML metadata under Agent Skills below. The host decides whether to load it |
| Navigation such as `context/AGENTS.md` | Optional | No description required. No recursive validation of arbitrary guides |

Root and task guides should explain where to start and when to confirm permission. See the [root guide example](usage.md#writing-the-root-agentsmd). `wk check` requires no particular heading, section order, keyword or language.

### Valid descriptions

Use the single-line format below for Domain and Tool AGENTS.md files only.

```markdown
---
description: Check survey definitions and citations.
---

Check responses against invitations and retain the survey period. Read survey.md as needed.
```

1. The first line must contain exactly `---`. No preceding blank line, BOM or heading. A second line containing exactly `---` must close the header within the first 4096 bytes. LF and CRLF are supported.
2. Include exactly one unindented, lowercase `description:` with an ASCII colon, preferably followed by one space. Use one UTF-8 line. The value must remain nonempty after trimming whitespace and optional paired single or double quotes. No internal control characters. Other fields do not contribute to the description.
3. No full YAML parsing. An unquoted value cannot start with `|`, `>`, `#`, `[` or `{`. Indented continuation lines are not joined. A field in the body cannot supply a missing header value.
4. Invalid descriptions produce `warning / discovery.description`. Keep the discovery path and never infer a summary from prose. A valid description longer than 120 characters is shortened for display without a warning. A valid header alone passes the description check. Agents judge whether the body is useful.

| Change | Expected result | Repair |
| --- | --- | --- |
| Tool has only a README | Error `discovery.guide` plus `capability.unknown-domain` if the prefix is invalid | Add or move guidance to the required entry |
| Capitalized `Description:`, indentation, duplicate field or multiline block | Warning `discovery.description` | Keep one unindented, single-line description inside a closed header |
| Root guide contains prose without a header | Pass | No metadata needed |
| Skill folder `research-verify` with `name: verify` and a valid description | Warning `skill.name` | Verify the intended ID and native name, then update references |

### Agent Skills

Keep one intact [standard package](https://agentskills.io/specification) in `skills/<name>/`. SKILL.md begins with YAML between `---` lines followed by Markdown. Preserve multiline text, scripts, references and assets. Only the header is parsed (1 MiB safety bound). Resources are neither scanned nor executed.

- Required `name` matches the directory, with 1–64 Unicode lowercase or uncased letters, numbers and hyphens. Leading, trailing and consecutive hyphens are invalid. Missing, invalid or mismatched names warn with `skill.name`. Legacy Kit IDs stay discoverable by directory. Check host support and references before renaming.
- Following the [skills-ref validator](https://github.com/agentskills/agentskills/blob/main/skills-ref/src/skills_ref/validator.py), trim name and apply Unicode NFKC to it and the directory name before checking length, characters and equality. Skill ID searches and domain prefix matching also use normalized forms. Exclusions, file access and returned paths use original names. Visible entries sharing a normalized ID each warn with `skill.name`. Search keeps all paths for manual disambiguation.
- Required `description` is nonblank text up to 1024 characters, including folded or block text. Missing or invalid values warn with `discovery.description`. Search matches the full description and displays up to 120 characters.
- Optional `license` and experimental `allowed-tools` are strings, `compatibility` has 1–500 characters and `metadata` maps strings to strings. Malformed or oversized headers and invalid optional fields warn with `skill.metadata`. Read YAML scalars as text following the reference parser. The reference validator recognizes only these six top-level fields. Extra host fields warn with `skill.metadata` while preserving the package and ID discovery. The host decides whether to load it.
- Association is optional. Reserve `common-` for shared skills, otherwise choose the longest known whole domain prefix. Unknown prefixes (such as `pdf-extract` without pdf) remain shared. Review ambiguities and typos manually and reference additional domains in prose.

## Workspace boundaries

A [minimal workspace](../examples/minimal) needs a root guide, `workspace-kit.json` and a real `context/` directory. README is optional. Missing context or a wrong directory type at context or repos produces `error / structure.invalid`. The optional root directories `todo/` and `local/` must be real directories. Their contents are not inspected.

- **Loading.** A minimal marker is `{"schemaVersion":2,"id":"studio","name":"Studio"}`. Shared configuration and optional `workspace-kit.local.json` must be regular JSON files of at most 64 KiB each. Unknown fields and trailing data are rejected. Shared configuration may describe responsibilities in `description` and declare `repositories`, `links`, `checks` and `exclude`. Local configuration allows only `repositories`, `links` and `exclude`.
- **IDs.** Except for Skills as detailed above, workspace and object IDs, task classifications and registration keys match `^[a-z0-9][a-z0-9_-]{0,79}$` and must be locally valid filenames when used on disk. The workspace name must be nonempty. Repository identities use `owner/repo`. Linked workspaces require a different ID and a path relative to the root. External checks need a description and command. Review and run them explicitly.
- **Scope.** Combine shared and local `exclude` patterns. Match individual names case-sensitively at every depth. Use `*` for zero or more characters, `?` for one character, `[a-z]` for a range and `[^a-z]` for its complement. Patterns cannot include path separators. Skip hidden and excluded entries during enumeration. Deny direct access to protected paths. Skipped objects have not been validated. Stop checkout resolution if exclusions prevent an unambiguous selection.

## Domains and capabilities

| Condition | Failure and repair |
| --- | --- |
| Enumerate only immediate object directories under `domains/`, `skills/` and `tools/`. Require real directories with valid IDs | Error `discovery.directory`. Correct the path or directory name. Loose files and internal scripts do not create objects |
| Tool IDs without hyphens or with the reserved `common-<name>` form are shared. All others must use `<existing-domain>-<name>` with a valid ID suffix | Error `capability.unknown-domain`. Check spelling and ownership. For shared `code-review` consider `common-code-review` and update references |
| Match the longest whole prefix. Given `order` and `order-risk`, `order-risk-review` belongs to `order-risk` | Directory existence and guide validity are separate. A missing domain guide produces `discovery.guide`. Restore the guide in the existing domain |

Check the prefix and entry independently. A readable guide still gets a description check when the prefix is invalid. An unavailable guide produces no secondary description warning. Invalid associations stay out of results and scoped previews.

Domains supply decision criteria, skills describe methods and tools provide independent operations. Prose may reference relative paths. Checks do not parse dependencies or run commands. `wk` previews at most six summaries in workspace, domain and task views. Tasks prioritize primary, related and shared entries. `wk find` searches visible entries. Agents read sources on demand. The host controls native skill loading.

## Tasks

### TASK.md

This minimal card passes header checks. See the [full example](../examples/team-en/task/first-review/TASK.md) for a handoff.

```markdown
# Check survey percentages

- Status: active
- Kind: general
```

| Subject | Condition | Failure |
| --- | --- | --- |
| Task directory | Immediate IDs under `task/` and `archive/` must be valid and unique across both. Optional `docs/`, `test/`, `output/`, `repos/` and `local/` must be real directories if present | Error `task.structure` |
| Card | Regular UTF-8 file up to 16 MiB. The header ends at the first unindented level-two heading or code fence and is limited to 64 KiB. Require an unindented `# Title`, valid status and valid kind ID | Error `task.card` |
| Fields | Write `- Field: value` unindented. A full-width colon is accepted. English keys are case-insensitive. Each field may occur only once across both languages. Indented known fields, unclosed comments and mixed comment lines are invalid. Standalone comments, unknown fields and body text cannot supply required fields | Error `task.card` |
| Lists | Separate values with ASCII commas. Require valid IDs and no duplicates per list. The primary domain cannot also be related. Task copies must be a subset of repositories | Error `task.card` |
| References | Existing acyclic parent chain, existing primary and related domain directories, registered repositories. Record parent IDs only on children | Error `task.reference` |
| Materials | Simple Markdown file links in plain text on active and archived cards should resolve to regular files under the same task’s `docs/`, `test/`, `output/` or `local/`. Skip code, quotations, comments, excluded entries and external links | Warning `task.material`. Verify the path or confirm a future deliverable |

**Material links.** Write `[label](docs/draft.md)` on one line. An initial `./` and a `#fragment` are optional. Check each path once per card in order of first appearance. Verify the path and file type without following symbolic links or reading file contents.

- One to three leading spaces still allow plain text. Skip `>` quotation lines, code indented with four spaces or a tab, fenced code and HTML comments. Inline code and comments hide only their own contents. For example, ``Run `wk` then see [Draft](docs/draft.md)`` still checks the draft. The example in ``Use `[Draft](docs/draft.md)` here`` is skipped.
- Require paired square brackets followed by a literal relative path in parentheses. `Text ](docs/example.md)`, an escaped `\[example](docs/example.md)` and full-width delimiters do not form links. Paths may contain Unicode text. Skip incomplete or multiline links and paths with queries or traversal components. Unclosed inline code hides the rest of its line. Unclosed fences and comments hide subsequent text until closed.
- Filenames may contain `[1]` or `(1)`. Check a complete link after an incomplete one even without separating spaces. For example, `[unfinished](docs/draft,[final](docs/final.md)` checks only `docs/final.md`.

Required fields are Status/当前状态 and Kind/类型. Optional fields are Next/下一步, Owner/负责人, Parent/父任务, Domain/主领域, Related/关联领域, Repos/仓库, Task Copies/任务副本 and Source Todo/来源待办. Valid states are planned/计划中, active/进行中, blocked/受阻, review/待评审 and done/已完成.

**Handoff.** Prefer level-two headings Goal, Scope and authorization, and Current work. Omitting a section does not fail structural checks. Read the original card if permission is missing or ambiguous. Ask if still unclear. Creating tasks or children requires explicit approval. Archived cards are read-only. Prefer `--if-match` to prevent lost updates to active cards.

### Optional versions.json

Both active and archived tasks may keep a version record beside TASK.md. Absence preserves existing behavior. The default offline `wk check` reports `task.versions` errors for visible records that are unreadable, malformed or inconsistent with the card or registry. Check the card and registry first. If the repository set changed, preview and refresh the active task. Review damaged records manually.

- Require a regular UTF-8 JSON file up to 64 KiB with `schemaVersion` 1. The keys of `repositories` must match the nonempty repository list on the task. Reject duplicate keys and unknown fields.
- Each `id` matches the registered `owner/repo`. Both `base` and `commit` are full lowercase hexadecimal Git object IDs of the same length (40 or 64 digits, nonzero). Optional `branch` is a nonempty branch name without a leading slash, spaces, colons, backslashes or control characters. Omit it for detached HEAD.
- Validation does not check remotes, object availability or the currently checked out revision. With permission, compare local checkouts with `wk repo status --task ID`. A difference does not invalidate other tasks or historical archives.

### Creating a task

`wk task new ID` creates only a planned TASK.md and handoff instructions in AGENTS.md. It grants no execution authority. The optional `--kind` classification ID defaults to `general` and needs no registration. Use `wk task list --kind prd` for an exact match. All classifications share the same files and behavior. Add materials separately with permission. An existing `templates/` is ordinary user data, outside checks and registration.

## Sharing and isolation

Active and archived tasks share the same boundaries. New workspaces let Git track cards, handoff guides, version records and selected text materials. Keep binary attachments, caches and machine-specific evidence in the corresponding `local/` directory. Default ignore rules also filter common attachments. Validation checks only the local paths below. It neither inspects attachment contents nor publishes files. Existing ignore rules are preserved.

Registration replaces only the shared configuration, preserving permissions, checks and exclusions. Resolve a peer from the workspace root. Store a relative path and a different workspace ID. Read only the peer’s shared marker. Remove its local mapping before unlinking. Removing a repository registration requires a complete inventory of active cards, archives and local mappings. Stop if any reference remains or inspection is incomplete. Registration never creates, moves or deletes a checkout.

Only an explicit `wk check run NAME` runs the configured argument list in the verified workspace root. Pass the arguments directly, forward output and nonzero exit codes, and reject `--json`. The `wk check list` command exposes only names and descriptions.

| Scope | Condition | Failure |
| --- | --- | --- |
| Default | Local overrides use only registered repository and link keys | Error `workspace.mapping` |
| Default | Target shared marker is readable and its ID matches. Do not expand linked tasks or capabilities | Error `workspace.link` |
| Default | Active tasks must not have obsolete `repo/` or undeclared copies. A declaration needs no prior checkout. Never fall back to a shared checkout for required copies | Error `task.structure` |
| Explicit `--git` | Registered repositories and required active task copies are available and match their identities. Required copies use only `task/<id>/repos/<name>` | Error `repository.unavailable` |
| Explicit `--git` | Git worktree and index can be safely verified | Error `local.git` on execution failure. Warning `local.skipped` if no worktree exists or `.git` is excluded |
| Explicit `--git` | [Machine paths](../examples/minimal/.gitignore) are ignored and untracked. Include local configuration plus local and repos at the root and in active and archived tasks | Error `local.tracked` for tracked paths, warning `local.ignore` for missing ignores |

Tools own their local data layout. Git ignore rules provide no access control. Confirm before deletion, tracking changes or handling sensitive data. Once authorized, repeat `wk check --git --json`.

**Maintenance.** Agree on conditions, positive and negative examples and severity before changing the implementation, examples and Rust regression cases. If an existing rule is clear, fix the deviation and add coverage. Follow the [approval policy](development.md#how-to-verify) before running regression.

## Todos and workspace links

- The shared marker accepts an optional single-line `description` of responsibilities. A nonempty value must contain visible text and no control characters. Loading rejects invalid settings. See the [app example](../examples/organization/app-workspace/workspace-kit.json). `wk workspace list --tree` follows only verified directed links and marks repeated, truncated, mismatched and unavailable nodes. Direct link checks stay unchanged.
- The optional task header `Source Todo` / `来源待办` must contain a valid ID. Invalid values report `task.card`. Multiple cards can cite the same source. Removing a Todo leaves these references valid.
- Each Todo is one regular UTF-8 file of at most 64 KiB at `todo/<id>.md`, alongside the root `task/` directory. Default checks verify only the optional directory type. Todo commands check the filename against the YAML header ID, status, workspace ID, optional source and repository keys. Workspace fields are informational. Archived Todos (done and dismissed) keep their paths.
