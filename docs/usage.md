# Commands and configuration

**English** · [简体中文](usage.zh-CN.md) · [Home](../README.md)

Use `--root DIR` to select a workspace explicitly. Otherwise, wk searches upward for the nearest `workspace-kit.json` and stops at a Git repository or worktree boundary (`.git`). If it finds no configuration, it uses the current directory. Invalid configuration produces an error. The `init` command always uses the specified directory or the current one.

From a nested repository, pass both the outer workspace root and the full task ID when working on an outer task. Reading configuration, tasks, or skills does not run external checks.

| Command | What it does |
| --- | --- |
| `wk version` | Print the CLI version. |
| `wk prime` | Identify the current task, count top-level tasks, and show up to five unfinished tasks with known status. |
| `wk task list` | List all top-level summaries, including completed tasks and tasks with unknown status. |
| `wk inspect` | Show the merged configuration, skill paths, declared repositories, and checks. |
| `wk init` | Create a minimal configuration in an existing directory. Stop if the file already exists. |
| `wk task new first-review` | Create a task directory and a planned task card. Stop if the directory already exists. |
| `wk check run tools` | Run a declared external check at the workspace root. |

Append `--json` to any of these commands except `check run`. Each part of a new task ID must start with a lowercase ASCII letter or digit. Use up to 80 lowercase ASCII letters, digits, hyphens, or underscores per part. Avoid names reserved by the operating system.

## Interface language

Help, summaries, workflow instructions, handoff checklists, and diagnostics use the first applicable setting.

1. For one command, pass `--lang en` or `--lang zh`. Put it before the command (`wk --lang zh workflow task`) or after the command and its ID (`wk task prime first-review --lang en`).
2. For a terminal session, run `export WK_LANG=en` in Bash or Zsh, or `$env:WK_LANG = 'en'` in PowerShell. Use `zh` for Simplified Chinese.
3. The default, `auto`, uses the first nonempty value of `LC_ALL`, `LC_MESSAGES`, and `LANG`. If all three are unset, wk checks the first preferred language on macOS or the user's UI language on Windows. Chinese locales (`zh` and its regional or script variants) select Simplified Chinese. Everything else, including `C` and `POSIX`, selects English.

Use `wk prime --lang auto` to bypass the session setting once. Run `unset WK_LANG` or, in PowerShell, `Remove-Item Env:WK_LANG` to restore automatic selection. An unsupported `WK_LANG` falls back to English. An invalid `--lang` exits with code 2 before running the command.

Commands, options, and status arguments always use English, for example `--status review`. Task text, project templates, external check output, and [JSON v1](client.md) stay the same in either interface. The built-in templates for new tasks and skills use English.

## Task resolution and subtasks

```text
task/
  survey/
    TASK.md
    local/
    subtask/
      sources/
        TASK.md
        local/
      outline/
        TASK.md
        local/
```

Each task has one card. The directory layout defines the parent and child relationship. If you set `tasksDir`, it replaces `task` in this layout. The top-level ID is `survey` and the full subtask ID is `survey/sources`. A single ID segment always selects a top-level task. Different parents can reuse the same subtask name.

Try the following in an empty directory with `wk` on your `PATH`.

```sh
wk init
wk task new survey
wk task new survey/sources --kind research
wk task new survey/outline
wk task list --parent survey
wk task list --parent survey --kind research
wk task prime survey/sources --json
wk task update survey/sources --status active --owner "Research editor" --next "Check the original" --add-fields --dry-run
```

To save the preview, remove `--dry-run` and pass the revision you read with `--if-match REV`. In `task/survey/subtask/sources/local`, run `wk prime` to check the current task, then `wk task prime --handoff`. Read the parent with `wk task prime survey`. Each card has its own status, owner, next step, and acceptance notes. Creating a subtask leaves permissions, write access, and other cards unchanged.

- `wk prime` reports workspace progress and the current context. It lists the card, revision, parent, materials directory, and regular `AGENTS.md` files from the root to the current directory. It also points to the configuration, workflow, guide, and skill selection files. Use `wk task prime ID` for the rules along the path to a specific card, its current work, and a sibling `NEXT.md` if present. You can link other materials in the card. The CLI does not open those links.
- At the root or outside the task tree, no task is selected. Inside a `subtask/` container, an excluded folder, a second level of subtasks, or a directory with a missing or misplaced card, resolution can fail. The CLI reports why and refuses implicit reads and writes. Check the root and give the full task ID to select a known card.
- Without a configuration file, work from the root or supply `--root` and a full ID. To enable automatic discovery from subdirectories, run `wk init` once at the workspace root. An explicit `wk prime --root DIR` inspects only that root. From a nested Git repository, use `wk task prime survey/sources --root DIR` to select an outer task.
- `wk task list --parent ID` scans only the parent's direct subtasks. The parent card must be a regular file. No subtasks means an empty list. Exclusions apply separately to parent and child names. Subtasks reuse the workspace template with their full ID. The directory layout is the only registry.

## Resuming work and handing it off

- `wk workflow [task|skill|review]` prints the built-in guidance and project entry points. `wk inspect` reports the version, workspace root, configuration, guide, and skill selection files.
- `wk task list --query topic --status review` searches IDs and summary titles by case-insensitive substring. You can use each filter on its own. Counts include every card in the selected scope.
- `wk task new ID` also creates a `local/` directory. `wk task show ID` prints the original UTF-8 text. `wk task prime ID` reports the path, revision, header, and a single `## Current work` or `## 本轮工作` section. The header and current work each have a 1,600-character limit. The summary lists up to 12 section titles, up to 12 explicit task links, and an existing `NEXT.md` path. It leaves linked material and historical decisions for the reader to check. The limit for an explicit single-card read is 16 MiB.
- `wk task prime ID --handoff` adds a checklist. Record the inputs you used, alternatives you ruled out, steps to reproduce the result, evidence, unverified work, and the recipient's decision. Include an accessible reference when handing work to someone on another machine.
- Inside a configured task directory, you can omit the ID for `task show`, `task prime`, and `task update`. Selection follows the directory. Branch names, timestamps, and other sessions have no effect.
- `wk task update ID --status active --next "Recheck the draft" --if-match REV` guards an edit with the revision you read. Change either field on its own or both together. Use `--next ""` to clear the next step. Supply one of the five built-in English status values. Updates preserve the body and formatting. Resolve duplicate, conflicting, or narrative fields manually. Preview missing fields with `--dry-run` and confirm additions with `--add-fields`. The preview's JSON revision belongs to the original file.
- A write uses an exclusive `.wk-update.lock` beside the card, rechecks the file, then replaces it. After an interrupted write, verify that no writer is active before examining any leftover lock. External editors do not share the lock. Reread the card before writing.

## Local skills

Run `wk skill list` to see names, descriptions, paths, and available `AGENTS.md` or `SKILLS.md` guides. Use `wk skill show NAME` for the complete text. Create a skeleton with `wk skill new NAME`, add a description, then run `wk skill check`.

Names can contain up to 64 lowercase letters, digits, and single hyphens. Start and end with a letter or digit. Validation checks direct child directories containing `SKILL.md` and skips resource-only directories. It checks the front matter's `name` and `description`, including simple scalars and common indented multiline values. It does not implement full YAML validation. The project and agent decide which skills to use.

## Repositories

`wk repo list` and `wk repo path NAME` resolve declared paths. Use `wk repo status` to check actual checkouts. An optional `local_repo_map.json` overrides paths by declared short name. It accepts absolute local paths and paths relative to the workspace root. Review local mappings before following them. The CLI does not read other workspaces' manifests.

`wk repo status [NAME]` checks the local Git root and the remote's `owner/repo` suffix against the manifest. It reports the branch, commit, modifications, and any known difference from the local upstream reference. Missing repositories, mismatches, and Git errors show as `unavailable`. The command reads local references only. It does not fetch, synchronize worktrees, or check nested submodules. Compare the results with the checkout and version recorded on the task card.

## Task cards

Save the following as `task/first-review/TASK.md` in a workspace that uses the default task directory.

```markdown
# Agree on the first delivery

- Status: active
- Next: Check the list for missing inputs

## Current work

Use draft A for this round. After delivery, record the recipient, what they accepted, any retests, and links to the evidence.
```

The summary comes from the header before the first level-two or deeper heading or code fence. UTF-8, a byte order mark, and CRLF are supported. Keep the header under 64 KiB and put goals, history, and evidence under headings. The summary shows up to 100 characters each for the title and next step. The full text stays in the file.

- Optional `- Kind: research` and `- Owner: Editor` fields accept single-line text. Two-column tables also work. The parser trims outer whitespace and omits empty or duplicate values. Unrelated edits preserve the original fields. Projects decide what each kind means.
- `wk task new ID --kind research` sets or overrides a template's kind. Use `wk task list --kind research` for an exact, case-sensitive match, optionally with other filters. Use `wk task update ID --kind research --owner Editor` to change either or both fields. An empty string clears a value. Missing fields and conditional writes follow the same rules as `--next`. Resolve duplicate fields manually.
- The parser recognizes `- Status: active`, `- 当前状态：进行中`, and two-column Markdown rows such as `| Status | active |`. The next step uses `Next` or `下一步`. You can also use `负责人` for the owner.
- Give the current status its own field and use it once. Missing, repeated, or unmapped statuses count as `unknown`. File dates, commits, archived folders, and body text do not determine progress.
- Within each status, tasks sort by directory name. The scanner reads regular `TASK.md` files in direct, visible task directories and skips symlinks and nested working files. A missing default task directory gives an empty list. A missing explicitly configured directory adds a warning. If one card is unreadable or incorrectly encoded, its path appears with an `unknown` status and the other results remain available. Failure to read the entire directory fails the command.
- Older Chinese cards can use `状态`, bold field names, full-width spaces, and sentence punctuation. A leading complete sentence such as `已完成。` can indicate completion when no status conflicts. Phrases such as `已完成初步验证` and `已合并` still need review. Update older cards when resuming or reviewing them.

| JSON status in sort order | Built-in Chinese value |
| --- | --- |
| `active` | 进行中 |
| `blocked` | 受阻 |
| `review` | 待评审 |
| `planned` | 计划中 |
| `done` | 已完成 |
| `unknown` | Check the original card. This value cannot be an alias target. |

## Configuration

`workspace-kit.json` is independent of an existing `workspace.json`. The default layout works without configuration. Workspace and workflow files each use `schemaVersion: 1` and have a 64 KiB size limit. Unknown fields, unsupported versions, and missing workflow or guide files produce errors.

```json
{
  "schemaVersion": 1,
  "name": "Example Studio",
  "workflow": "workflow/team.json",
  "tasksDir": "work",
  "skillsDir": "skills",
  "repositories": {"editor": "repos/editor"},
  "statusAliases": {"awaiting approval": "review"}
}
```

The CLI applies settings in this order.

1. Defaults use the root directory name, `task`, and `skills`.
2. The optional `workflow` path selects one local shared configuration file, such as [team.json](../examples/team-en/workflow/team.json). It accepts the fields below and `schemaVersion`. Imports are one level deep.
3. Nonempty workspace paths override shared paths. Aliases, checks, and repositories merge by key. A workspace check replaces the entire check with the same name. Exclusions from both files apply. Only the workspace file may set `name` and `workflow`.

| Field | Meaning |
| --- | --- |
| `tasksDir` | Parent directory for tasks. |
| `taskTemplate` | Markdown template for new tasks. Leave it out to use the built-in format. |
| `repositoryManifest` | Existing JSON manifest listing repositories. The `repositories` map overrides paths by short name. |
| `exclude` | Case-sensitive patterns such as `["tmp*"]` for direct child directories of task and skill roots. Patterns match a single name without separators. Matching task names cannot be created. |
| `skillsDir` | Root for direct child directories with a `SKILL.md` file. Inspection lists paths without loading the full instructions or deciding whether a skill is active. |
| `guide` | Relative path to the workflow guide or context index. |
| `repositories` | Short names mapped to paths inside the workspace. Declaring a path does not clone or verify a repository. |
| `statusAliases` | Exact mappings to built-in English statuses. Built-in meanings are fixed. |
| `checks` | Check IDs mapped to descriptions and command argument arrays. |

Use forward slashes and paths relative to the selected workspace root. Avoid absolute paths, parent directory references, and remote URLs in the shared configuration. Teams can version their shared workflow files. Each project chooses a copy to adopt. Updating the CLI leaves those files in place.

## Task templates and repository manifests

`wk inspect` renders a trial task in memory and checks the referenced manifest. Each file has a 64 KiB limit. Task queries can run without reading either file.

- Save the [template](../examples/team-en/templates/task/TASK.md) as UTF-8 with a single `planned` status in the header. Task creation replaces `<task-id>` and `<任务名称>` with the full ID. Legacy placeholders such as `- 当前状态（候选值）` become `- 当前状态：计划中`. The placeholders `- 下一步（说明）` and `- 下一步：<说明>` become an empty next step. Other sections are preserved.
- The [repository manifest](../examples/team-en/workspace.json) uses `schemaVersion: 1` and a `repos` array. The last segment of each `id` is the short name. Each `path` is relative to the workspace root. Duplicate short names are errors. Manifest reading stops at direct declarations. Local path overrides and Git identity checks remain separate.

## External checks

```json
{
  "schemaVersion": 1,
  "checks": {
    "tools": {"description": "Show the installed Git version", "command": ["git", "--version"]}
  }
}
```

Check IDs follow the task ID character rules. Review commands with `wk inspect` before running them. The first array element is the executable. The remaining elements are individual arguments, with no implicit shell. A check runs with your permissions and environment and can write files or access the network. Run checks only in trusted projects. Keep credentials out of commands and arguments because `inspect` displays them. On Windows, specify the executable and include the interpreter explicitly for scripts.
