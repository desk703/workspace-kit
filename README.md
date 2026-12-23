# Workspace Kit

**English** · [简体中文](README.zh-CN.md)

**Pick up a task where the last session left off.** Workspace Kit is a cross-platform CLI from [Desk 703](https://github.com/desk703). People and AI agents share the same local Markdown task files. Run `wk prime` to see what's in progress, what's blocked, and what to do next.

It works offline in a regular folder or a Git repository. You can start without a configuration file. Desktop apps and other tools can read the same records with `--json`.

[Commands and configuration](docs/usage.md) · [Client integration](docs/client.md) · [Example workspace](examples/team-en) · [Upgrade notes](docs/changes.md) · [Maintenance](docs/maintenance.md)

## Quick start

Build from `main` with Go 1.25 or later. The following commands use the fictional editorial team included in this repository.

```sh
git clone https://github.com/desk703/workspace-kit.git
cd workspace-kit
go build -o bin/ ./cmd/wk
```

On macOS or Linux, run these commands from the repository root.

```sh
./bin/wk prime --root examples/team-en --lang en
./bin/wk inspect --root examples/team-en --lang en
./bin/wk task list --root examples/team-en --json
```

On Windows, use PowerShell.

```powershell
.\bin\wk.exe prime --root examples/team-en --lang en
.\bin\wk.exe inspect --root examples/team-en --lang en
.\bin\wk.exe task list --root examples/team-en --json
```

One task is done and another needs review. Look for this line in the `prime` summary.

```text
[review] "work/first-review/TASK.md"  Choose topics for the first issue  → Editor to approve the shortlist
```

Open the [task card](examples/team-en/work/first-review/TASK.md) to see where that line came from. The team maps its own status, `awaiting approval`, to `review`. Use `task list` to see all top-level tasks and `inspect` to find the guide, repository paths, skills, and available checks.

The [Chinese example](examples/team) uses the same task IDs.

## CLI language

`wk` uses English unless it detects a Chinese locale, in which case it uses Simplified Chinese. Try both interfaces on the same task.

```sh
./bin/wk prime --root examples/team-en --lang en
./bin/wk prime --root examples/team-en --lang zh
```

`--lang` applies to one invocation. Set `WK_LANG=en` to keep English across commands. Task text and `--json` output stay the same in both languages. See [language settings](docs/usage.md#interface-language).

## Use wk in a project

1. Put the same version of `wk` on each machine's `PATH`, or tell the project where to find it. Build it above or use a [locally built and verified package](docs/maintenance.md) for your platform.
2. Run `wk prime` in the project directory. By default, it reads `task/<id>/TASK.md`. See the sample [workspace-kit.json](examples/team-en/workspace-kit.json) to change the directory or map your own status names.
3. Give your agent a starting point in the project's `AGENTS.md`. For example, add the following paragraph.

> Run `wk prime` in this repository before resuming work. Read `wk workflow` when you need the shared instructions. Follow this project's rules and permission limits. If wk is unavailable, open the relevant task card and project guide directly.

One executable can serve several independent workspaces. Each project owns its configuration, templates, and working practices.

## Keep your existing layout

If you already have a task template or repository manifest, point to it in `workspace-kit.json` or a shared [workflow file](examples/team-en/workflow/team.json). Omit any fields you don't need.

```json
{
  "schemaVersion": 1,
  "taskTemplate": "templates/task/TASK.md",
  "repositoryManifest": "workspace.json",
  "exclude": ["tmp*"]
}
```

Check the paths and exclusions with `wk inspect`, then run `wk task list` to find older cards that need attention. Both commands are read-only. When you're ready, `wk task new first-review` creates a card from your template with status `planned`.

## Tasks and subtasks

The workspace summary counts top-level tasks. The example's `first-review` task has two subtasks that can be handed off separately. List both, then read the handoff for the person checking sources.

```sh
./bin/wk task list --root examples/team-en --parent first-review
./bin/wk task prime first-review/sources --root examples/team-en --handoff
```

Inside a configured subtask directory, run `wk prime` to confirm the current ID, parent, and rules. Then run `wk task prime --handoff`. To add a research subtask to an existing task named `survey`, use `wk task new survey/sources --kind research`. Each project defines its own kinds.

**Upgrade clients that write task files to 1.1 or later before using subtasks.** Older versions can select the parent by mistake. See [task resolution and subtasks](docs/usage.md#task-resolution-and-subtasks).

## Everyday commands

```sh
wk workflow task
wk task list --status review
wk task prime first-review --handoff
wk task update first-review --status active --next "Review the shortlist" --dry-run
wk skill list
wk repo status
```

With `wk` on your `PATH`, run these commands in a configured workspace or append `--root examples/team-en` from this repository. Check the reported root first. To save an update, remove `--dry-run` and pass the card's latest revision with `--if-match`. Edit the body in Markdown. A handoff prints a summary and leaves files and sessions in place.

The executable includes `wk workflow` and its `task`, `skill`, and `review` topics. Replacing the executable updates these instructions without changing project files, templates, or local rules. Existing v0.2 configurations still work. Keep the previous executable if you need to roll back.
