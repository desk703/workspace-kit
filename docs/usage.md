# Working with a workspace

[简体中文](usage.zh-CN.md) · [Home](../README.md)

## Install wk

Download the archive for your operating system and processor from [GitHub Releases](https://github.com/desk703/workspace-kit/releases). Compare its SHA-256 with the matching line in `SHA256SUMS` before extracting it. Put `wk` or `wk.exe` in a directory on the agent's PATH and run `wk version` from the same terminal the agent uses.

If there is no release yet, build from the repository root using Go 1.25 or newer.

```sh
go build -o bin/wk ./cmd/wk
export PATH="$PWD/bin:$PATH"
wk version
```

On Windows, use `go build -o bin/wk.exe ./cmd/wk` and add the full path to `bin` to PATH. Source builds report `dev` and skip upgrades. Product releases start at v1.0.0. The workspace and JSON formats use schemaVersion 2.

## Entry points

Run `wk`. Discovery stops at the nearest workspace-kit.json or Git boundary, including a worktree .git file. A missing workspace reports how to initialize one. `--root DIR` uses that exact workspace root as the starting location. From a nested repository specify both the outer root and a task ID.

Use `wk --help` or `wk task update --help`. Put positional arguments before flags. The CLI and newly generated files default to English. Use `WK_LANG=zh` for Chinese or `WK_LANG=auto` to follow the system. A single `--lang en|zh|auto` overrides WK_LANG. Only auto consults LC_ALL, LC_MESSAGES, LANG and the system locale in that order. Switching languages leaves existing guides and cards untouched. `wk version` reports the CLI version. See [JSON v2](client.md) for `--json`.

## Versions and upgrades

- `wk update --check --json` only queries GitHub Latest for a stable release. It sends no workspace data and times out after five seconds. If networking is permitted, an agent may run this once after successful initialization or formal task creation. Mention the current and newer versions only when an update is available. Ignore lookup failures. Add this guidance to existing AGENTS.md files as needed. Ordinary commands never trigger checks.
- Run `wk update` only on explicit user request. It downloads the platform archive from the official GitHub release, checks the SHA-256 digest, archive contents and executable version, then replaces only this executable. For a major upgrade, review the release notes and obtain explicit approval before using `wk update --major`. No downgrades. Install manually for first use or a read-only installation.
- The checksum list and archive come from the same release. SHA-256 detects corrupted downloads but cannot detect replacement of both files together.

## Workspace

Run `wk workspace init --name studio` in an existing folder. It creates AGENTS.md, workspace-kit.json, context/ and .gitignore. It preserves existing guides and Git rules and refuses to overwrite a workspace configuration. For existing guides, suggest running wk first and using wk find as needed. README.md is optional. Commit the .gitkeep created in an empty context/ so clones retain the directory.

`wk workspace link notes ../notes` registers an initialized workspace relative to this root. `wk workspace list` shows direct links. `wk workspace unlink notes` drops the reference only. Prefer relative paths for shared links.

Share knowledge, capabilities and selected tasks through Git. Tools can keep data under `local/` at the root, with any layout, creating directories as needed. Use `task/<id>/local/` for private task material. Separate clones have independent directories. People sharing a checkout share its local files. Review existing ignore rules against the [example](../examples/minimal/.gitignore) for local mappings, runtime data and checkouts. Git ignores do not protect tracked files or restrict read access.

## Discover domains and capabilities

At the root, `wk` previews up to six capabilities. In a task it prioritizes the primary domain, related domains and shared entries. In a domain it shows that domain and shared entries. Use `wk find` for the whole workspace, `wk find research` to search IDs and summaries, or use `--kind domain`, `--kind skill` or `--kind tool` to select one type. Combine filters with `wk find survey --kind skill --json`.

- Use [skills/&lt;id&gt;/SKILL.md](../examples/team-en/skills/research-verify/SKILL.md) for skills and [tools/&lt;id&gt;/AGENTS.md](../examples/team-en/tools/common-ratio/AGENTS.md) for tools. Each domain needs [domains/&lt;id&gt;/AGENTS.md](../examples/team-en/domains/research/AGENTS.md). Keep private scripts inside their skill. Reference shared tools by path.
- IDs follow task naming rules. `research-verify` matches an existing `domains/research/`. The longest whole domain prefix wins. Names without hyphens and the reserved `common-` prefix denote shared capabilities. If an old name such as `code-review` has no matching domain, rename it to `common-code-review` and update references. Add AGENTS.md to tools with only a README.
- Discovery inspects only immediate subdirectories, skips hidden and excluded entries and rejects links. Invalid entries fail `wk check`. `wk find` still lists valid entries.
- Start each domain, skill and tool guide with a closed header within the first 4 KiB. Include a single top-level `description` line. Keep the standard `name` in SKILL.md. Kit uses the directory ID and shows up to 120 characters of the description. An absent or unsupported summary produces a warning. The path remains discoverable. Workspace and task instructions need no such header.
- Treat summaries as hints. Agents can use native skills or read the required guide at its workspace-relative path. Kit does not register skills, run tools or search linked workspaces. Verify scope and instructions before executing anything.

Example tool guide. Only the header supplies the summary.

```markdown
---
description: Check survey percentages and identify the denominator.
---

Use one decimal place.
```

## Tasks

```sh
wk task templates
wk task templates dev
wk task new export --kind dev
wk task new verify --kind research --parent export
wk task list --parent export --kind research
wk task show verify --handoff --json
wk task update verify --status active --next "Check sources" --dry-run
wk task archive verify
wk task list --archived
wk task show verify --archived
wk task restore verify
```

IDs use 1–80 lowercase ASCII letters, digits, hyphens or underscores, starting with a letter or digit. Create a task or child only with explicit human authorization. A child stays at `task/<id>` with a Parent reference. Archive moves one directory without changing status or children. Relocate task checkouts first. Restore before editing.

- Both `new` and `update` accept `--parent`, `--owner`, `--domain`, `--related research,design` and `--repos api,web`. Domains must exist and repositories must be registered. Clear references with an empty value on update. Filter lists with `--status`, `--kind`, `--query`, `--domain` or `--parent`.
- Inside the task, omit the ID for `show` and `update`. Show returns the entire card unless you request a handoff. Preview with `--dry-run`. Pass the last read revision to `--if-match REV` when applying an update. States are planned, active, blocked, review and done.
- The header ends at the first flush-left second-level heading or code fence. Start titles and fields in column one. Reads, previews and writes use the same boundary. Fields in comments are ignored. Move indented examples of fields into the body or align real fields to the left. Include a title, Status and Kind. Other fields are Next, Owner, Parent, Domain, Related, Repos and Task Copies. Each may occur once. Chinese equivalents are supported. Edit the body directly. Put progress under `## Current work`. The card limit is 16 MiB, the header limit 64 KiB.

## Templates

Every task starts with AGENTS.md and TASK.md. The general default adds nothing else. Dev adds docs, repos, test and local. Debug adds docs, test and local. Research adds docs, output and local. Missing optional folders are fine. Generated local folders include Git ignore rules.

Add a [custom template](../examples/team-en/templates/task/article/TASK.md) under `templates/task/<kind>/`. Include TASK.md with a title and planned status. Optional AGENTS.md extends the basic instructions. The kit copies UTF-8 files, replacing `<task-id>` in the card and supporting files. List empty directories in directories.txt, one relative path per line. No hooks run. Links, hidden entries, workspace markers and escaping paths are rejected. Keep to 512 entries, 64 KiB per file and 4 MiB total. Same-name templates replace built-in cards and directories. Existing tasks stay unchanged.

## Repositories and checks

```sh
wk repo add api example/api
wk repo list
wk repo path api
wk task update export --repos api --task-copies api
wk repo status --task export
wk check list
wk check
wk check --git
```

`wk repo remove api` drops only the registration. First clear references in active and archived cards, custom template headers and local mappings. An incomplete inventory blocks removal. A mention in prose does not.

The default is `repos/api`. Override it in workspace-kit.local.json with `{"repositories":{"api":"../local-api"}}`. Isolated checkouts live at `task/<id>/repos/api`. The CLI stays `wk repo`.

| Card and directory | Resolution |
| --- | --- |
| `--repos api` with no task copy | Shared checkout with optional local mapping |
| Also set `--task-copies api` | Require that task's checkout. A missing copy is unavailable |
| Undeclared task checkout or obsolete singular directory | Stop selection and reconcile layout and card |

Both flags work on new and update. Each required copy must be in Repos. The example registers a requirement. Prepare the checkout separately before running `wk check --git`. Inside a task, list, path and status use that task by default. Select another with `--task ID`. Path returns an unverified location and fails on uncertain selection. Use status to verify the actual branch and revision before editing.

Before archiving, relocate checkouts using the project's procedure and clear the requirement with `wk task update export --task-copies ""`. Archive and restore inspect the entire source tree, including hidden paths. Git markers, nested workspaces, symlinks, outstanding copies and unverifiable contents block the move. Kit never cleans worktrees.

Status uses local Git to inspect the checkout root, owner/repo suffix of origin, branch, commit, upstream references and working tree. The suffix check does not authenticate the host. Plain `wk check` validates structure, references and templates. Missing simple card links to files under docs, test, output or local produce nonblocking warnings. Add `--git` to verify registered and active task checkouts, including missing copies. `wk check run NAME` executes only the selected trusted argument array from the workspace root.

When adopting or restructuring a workspace, run `wk check --json`. Review each path, code and suggestion. Fix only authorized issues, then rerun the same check. Warnings alone leave the exit status at zero. Kit never applies a fix.

In a Git worktree, `wk check --git --json` also checks the index and effective ignore rules for the [local paths](../examples/minimal/.gitignore), including active and archived tasks. A missing ignore rule warns. A tracked local path fails even if now ignored. Review the index privately and seek approval before changing tracking or deleting anything. The check uses path probes without writing files. Global ignore rules can differ across machines, so confirm the shared rules in a fresh clone.

## Workspace identity and visibility

Initialization generates a stable id or accepts `wk workspace init --id studio`. The display name may change. Shared links store relative paths. Only the target's shared marker is checked. Tasks, permissions and checks stay with their owner. In `workspace-kit.local.json` use `{"links":{"notes":"../my-notes"},"exclude":["restricted"]}` for local locations and additional exclusions. A missing or mismatched target fails `wk check`.

```json
{"schemaVersion":2,"id":"studio","name":"Studio","links":{"notes":{"id":"notes","path":"../notes"}},"exclude":["tmp*","private"]}
```

Each `exclude` pattern matches individual file or directory names at any depth using case-sensitive Go `path.Match` without separators. Shared and local patterns add together. Root markers and configuration bootstrap discovery. Kit checks exclusions before subsequent file reads and directory traversal. Direct requests fail, listings skip protected entries and templates containing excluded entries cannot be copied. Host, Git and external commands enforce their own access controls.

Task startup and handoff read the Goal, Scope and authorization, and Current work level-two headings. Missing or unreliable authorization is unconfirmed. Check the card before acting. `wk task list` can return a partial result with warnings. Broken cards still fail `wk check` and incomplete inventories block deregistration. `wk check list` shows names and purposes only.

## Template reference checks

| Reference | Validation |
| --- | --- |
| Parent, Domain, Related, Repos and Task Copies in the starter header | Preview, check and creation validate existing parents and domains, registered repositories and the copy subset. Checkout may follow later |
| Files and directories the template creates | Preview validates the layout. Unsafe paths, symlinks, hidden or excluded materials block creation |
| Links in the body | Write `[report](docs/report.md)` before the report exists. After creation, `wk check` only warns about missing simple links under docs, test, output and local |

Hints skip lines with backticks, indented examples, fences, quotes and comments. Kit never follows links recursively. If your project requires a specific input, explicitly run its own check with `wk check run`.

## Handling uncertainty

- Archive and restore check combinations of Git administrative entries in the same directory. Bare repositories, separate Git directories and worktree registrations can block a move regardless of suffix. Identify dependent worktrees and relocate them through the owning project's workflow. Check `git worktree list` and each checkout's `git status` before retrying. Avoid moving administrative files manually. Kit does no cleanup or repair.
- Only clear standalone HTML comment hints are ignored. Mixed or multiline comments, indented examples, fences, blockquotes, duplicate or overlong authorization sections can leave authorization unconfirmed. Read `wk task show`. Never infer permission from the next step. Keep questions, discussions and reviews read-only.

## Migration and rollback

1. Keep the old program, workspace, untracked files and ignored material. Run `wk workspace init` in a separate directory. Register repositories, links and local paths again. wk does not convert old workspaces automatically.
2. Place templates under `templates/task/<kind>/`. Use flat task IDs unique within each workspace and record Parent on the child. Verify status, permissions, references, evidence and actual checkouts against each original card. Relocate worktrees through Git.
3. For local-only tasks ignore `/task/` and `/archive/`. For shared tasks include both AGENTS.md and TASK.md plus required parent cards. Exclude private material and checkouts. Verify with `git check-ignore -v` and `git ls-files`. Ignore rules do not untrack existing files.
4. Update scripts for [JSON v2](client.md), run `wk check` in a fresh checkout and try a handoff. To roll back, pause writes, account for new work and switch both the executable and the directory.
