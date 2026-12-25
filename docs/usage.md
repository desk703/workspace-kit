# Working with a workspace

[简体中文](usage.zh-CN.md) · [Home](../README.md)

## Entry points

Run `wk`. Discovery stops at the nearest workspace-kit.json or Git boundary, including a worktree .git file. A missing workspace reports how to initialize one. `--root DIR` uses that exact workspace root as the starting location. From a nested repository specify both the outer root and a task ID.

Use `wk --help` or `wk task update --help`. Put positional arguments before flags. `--lang en|zh|auto` overrides WK_LANG, LC_ALL, LC_MESSAGES, LANG and the system locale in that order. Generated guides and cards retain their creation language. `wk version` reports the CLI version. See [JSON v2](client.md) for `--json`.

## Workspace

Run `wk workspace init --name studio` in an existing folder. It creates README.md, AGENTS.md, workspace-kit.json and context/. Existing regular guides are preserved. Check that they direct agents to run wk. Existing configurations cannot be overwritten. Git does not track empty folders. Include a useful context document when sharing or recreate the empty directory on checkout.

`wk workspace link notes ../notes` registers an initialized workspace relative to this root. `wk workspace list` shows direct links. `wk workspace unlink notes` drops the reference only. Prefer relative paths for shared links. Keep private material out of headers and exclude machine paths and working copies from Git, e.g. `/workspace-kit.local.json`, `/repos/`, `/task/*/repos/`, `/task/*/local/` and `/archive/*/local/`.

A domain can provide navigation in `domains/<id>/AGENTS.md`. Only open relevant sources. Discovery grants no permission.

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
- The header is a Markdown list before the first second-level heading or fence. Include a title, Status and Kind. Other fields are Next, Owner, Parent, Domain, Related, Repos and Task Copies. Each may occur once. Chinese equivalents are supported. Edit the body directly. Put progress under `## Current work`. The card limit is 16 MiB, the header limit 64 KiB.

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

Remove unused registrations with `wk repo remove api`. The default is `repos/api`. Override it in workspace-kit.local.json with `{"repositories":{"api":"../local-api"}}`. Isolated checkouts live at `task/<id>/repos/api`. The CLI stays `wk repo`.

| Card and directory | Resolution |
| --- | --- |
| `--repos api` with no task copy | Shared checkout with optional local mapping |
| Also set `--task-copies api` | Require that task's checkout. A missing copy is unavailable |
| Undeclared task checkout or obsolete singular directory | Stop selection and reconcile layout and card |

Both flags work on new and update. Each required copy must be in Repos. The example registers a requirement. Prepare the checkout separately before running `wk check --git`. Inside a task, list, path and status use that task by default. Select another with `--task ID`. Path returns an unverified location and fails on uncertain selection. Use status to verify the actual branch and revision before editing.

Before archiving, relocate checkouts using the project's procedure and clear the requirement with `wk task update export --task-copies ""`. Archive and restore inspect the entire source tree, including hidden paths. Git markers, nested workspaces, symlinks, outstanding copies and unverifiable contents block the move. Kit never cleans worktrees.

Status uses local Git to inspect the checkout root, owner/repo suffix of origin, branch, commit, upstream references and working tree. The suffix check does not authenticate the host. Plain `wk check` validates structure, references and templates. Missing simple card links to files under docs, test, output or local produce nonblocking warnings. Add `--git` to verify registered and active task checkouts, including missing copies. `wk check run NAME` executes only the selected trusted argument array from the workspace root.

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
| Direct links to `docs/` and `test/` in a starter TASK.md | Bundle each input such as `[input](docs/brief.md)`. Missing inputs and escaping paths fail before task creation |
| Future deliverables or local evidence | Links to `output/` and `local/` may precede the files. Describe future documents in prose and link them after creation |
| Existing cards and ordinary business documents | Missing simple links to the four conventional material directories in existing cards yield warnings. Projects own external URLs and links in ordinary documents |

Only simple inline file links are recognized here. Fenced examples and single standalone comment hints are ignored. Kit does not recursively fetch documents or execute scripts. Templates affect new tasks only.

## Handling uncertainty

- Archive and restore check combinations of Git administrative entries in the same directory. Bare repositories, separate Git directories and worktree registrations can block a move regardless of suffix. Identify dependent worktrees and relocate them through the owning project's workflow. Check `git worktree list` and each checkout's `git status` before retrying. Avoid moving administrative files manually. Kit does no cleanup or repair.
- Only clear standalone HTML comment hints are ignored. Mixed or multiline comments, fences, blockquotes, duplicate or overlong authorization sections can leave authorization unconfirmed. Read `wk task show`. Never infer permission from the next step. Keep questions, discussions and reviews read-only.
