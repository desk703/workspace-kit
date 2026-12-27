# Workspace conventions for wk check

[中文](workspace.zh-CN.md) · [Home](../README.md) · [Usage](usage.md) · [JSON v2](client.md)

> The [Chinese specification](workspace.zh-CN.md) is the single source of truth for `wk check`. This translation follows its checks, diagnostics and repairs. See the home page for design principles.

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
| `skills/<id>/SKILL.md` | Error `discovery.guide` | Description rules below. Prefer a native `name` matching the directory ID. Warning `skill.name` for an explicit, different single-line name. Missing names remain discoverable |
| Navigation such as `context/AGENTS.md` | Optional | No description required. No recursive validation of arbitrary guides |
| `templates/task/<kind>/AGENTS.md` | Optional | Validate as a template file and append verbatim to task guidance. No description required |

Root and task guides should tell agents where to start and when to confirm permission. This root guide is an example. No particular heading, section order, keyword or language is required.

```markdown
Run wk first. Use wk find to locate relevant sources, skills and tools.
Run wk check --json on handoff or structural changes. Repair as authorized and recheck.
Verify permission before creating tasks, expanding scope or running tools.
```

### Valid descriptions

Use this format for [domains](../examples/team-en/domains/research/AGENTS.md), [tools](../examples/team-en/tools/common-ratio/AGENTS.md) and [skills](../examples/team-en/skills/research-verify/SKILL.md). A skill can add `name: research-verify` in the same header. The name check compares a single unindented, single-line `name:` value exactly to the directory ID after trimming whitespace and paired quotes. Skip missing, repeated or unrecognizable values.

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
| Tool has only a README | Error `discovery.guide` | Add or move guidance to the required entry |
| Capitalized `Description:`, indentation, duplicate field or multiline block | Warning `discovery.description` | Keep one unindented, single-line description inside a closed header |
| Root guide contains prose without a header | Pass | No metadata needed |
| Skill folder `research-verify` with `name: verify` and a valid description | Warning `skill.name` | Verify the intended ID and native name, then update references |

## Workspace boundaries

A [minimal workspace](../examples/minimal) needs a root guide, `workspace-kit.json` and a real `context/` directory. README is optional. Missing context or a wrong directory type at context, templates or repos produces `error / structure.invalid`. If present, root `local/` must also be a real directory. Its contents are not inspected.

- **Loading.** A minimal marker is `{"schemaVersion":2,"id":"studio","name":"Studio"}`. Shared configuration and optional `workspace-kit.local.json` must be regular JSON files of at most 64 KiB each. Unknown fields and trailing data are rejected. Shared configuration may declare `repositories`, `links`, `checks` and `exclude`. Local configuration allows only `repositories`, `links` and `exclude`.
- **IDs.** Workspace and object IDs, template kinds and registration keys match `^[a-z0-9][a-z0-9_-]{0,79}$` and must be valid local filenames. The workspace name must be nonempty. Repository identities use `owner/repo`. Linked workspaces require a different ID and a path relative to the root. External checks need a description and command. Review and run them explicitly.
- **Scope.** Combine shared and local `exclude` patterns. Match individual names case-sensitively at every depth. Use `*` for zero or more characters, `?` for one character, `[a-z]` for a range and `[^a-z]` for its complement. Patterns cannot include path separators. Skip hidden and excluded entries during enumeration. Deny direct access to protected paths. Skipped objects have not been validated. Stop checkout resolution if exclusions prevent an unambiguous selection.

## Domains and capabilities

| Condition | Failure and repair |
| --- | --- |
| Enumerate only immediate object directories under `domains/`, `skills/` and `tools/`. Require real directories with valid IDs | Error `discovery.directory`. Correct the path or directory name. Loose files and internal scripts do not create objects |
| Skill and tool IDs without hyphens or with the reserved `common-<name>` form are shared. All others must use `<existing-domain>-<name>` with a valid ID suffix | Error `capability.unknown-domain`. Check spelling and ownership. For shared `code-review` consider `common-code-review` and update references |
| Match the longest whole prefix. Given `order` and `order-risk`, `order-risk-review` belongs to `order-risk` | Directory existence and guide validity are separate. A missing domain guide produces `discovery.guide`. Restore the guide in the existing domain |

Domains supply decision criteria, skills describe methods and tools provide independent operations. Prose may reference relative paths. Checks do not parse dependencies or run commands. `wk` previews at most six summaries in workspace, domain and task views. Tasks prioritize primary, related and shared entries. `wk find` searches visible entries. Agents read sources on demand. The host controls native skill loading.

## Tasks and templates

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

Required fields are Status/当前状态 and Kind/类型. Optional fields are Next/下一步, Owner/负责人, Parent/父任务, Domain/主领域, Related/关联领域, Repos/仓库 and Task Copies/任务副本. Valid states are planned/计划中, active/进行中, blocked/受阻, review/待评审 and done/已完成.

**Handoff.** Prefer level-two headings Goal, Scope and authorization, and Current work. Omitting a section does not fail structural checks. Read the original card if permission is missing or ambiguous. Ask if still unclear. Creating tasks or children requires explicit approval. Archived cards are read-only. Prefer `--if-match` to prevent lost updates to active cards.

### Custom templates

Violations in `templates/task/<kind>/` produce `error / template.invalid`. Preview changes to the [example template](../examples/team-en/templates/task/article) before creating a task.

- `TASK.md` requires a title and planned status. The directory may supply the kind. Apply the same reference rules as task cards. `directories.txt` declares one relative directory per line. Replace `<task-id>` only in the card and ordinary copied file contents.
- Allow only directories and regular UTF-8 files, at most 512 entries, 64 KiB per file and 4 MiB total. Reject hidden entries, links, exclusions, nested workspace markers, path escapes and file/directory collisions.
- Validate all known outputs. Declared directories and generated files must not be excluded. Ordinary files must not occupy the five task directory names. Reject obsolete `repo/` and undeclared copies under `repos/`. Checks, previews and creation must agree. Check built-ins only when selected. Creation also verifies the actual ID, supplied changes and write conditions.

## Sharing and isolation

Registration replaces only the shared configuration, preserving permissions, checks and exclusions. Resolve a peer from the workspace root. Store a relative path and a different workspace ID. Read only the peer’s shared marker. Remove its local mapping before unlinking. Removing a repository registration requires a complete inventory of active cards, archives, templates and local mappings. Stop if any reference remains or inspection is incomplete. Registration never creates, moves or deletes a checkout.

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

**Maintenance.** Agree on conditions, positive and negative examples and severity before changing the implementation, examples and [Rust regression tests](development.md). If an existing rule is clear, fix the deviation and add regression coverage.
