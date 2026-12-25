# Workspace Kit

English · [简体中文](README.zh-CN.md)

**Let an AI agent pick up a task in a new session.** Workspace Kit gives people and agents a shared record of the goal, the work so far, what is allowed, and what comes next. It lives in local Markdown files alongside the work.

Open a workspace to see the team's guides and projects. Open a task folder to continue that specific task. The same small CLI, `wk`, helps an agent find the right files from either location.

[Quick start](#quick-start) · [Design principles](#design-principles) · [How it works](#how-it-works) · [Examples](#examples)

## Quick start

Use an agent that can read local files and run terminal commands. [Install wk](docs/usage.md#install-wk) and open an empty directory. You can give the agent these two prompts without learning the CLI.

**1. Start a task in the empty directory.**

> Use `wk --help` to find the commands you need. Initialize a workspace named Studio here and create a development task called `export`. Record the goal (export orders to CSV), the next step (confirm column names), and the scope (planning only). Do not implement the export.

Look for **`task/export/TASK.md`**. You should be able to read the goal and the next step yourself.

**2. Hand it off.** Start a fresh session in `task/export/` without pasting the previous conversation.

> Run `wk` here and read the task card. What are we trying to do, what is still undecided, and what can you do within the current scope? Report only. Do not edit files.

The agent should identify the CSV export and the pending column names, then stop before writing code. You can repeat this with another agent that has access to the same files.

## Design principles

- **Keep decisions with the work.** A person can inspect, edit, or version the original card. After authorized work, the agent records decisions, evidence, and the next step there.
- **Use location to select context.** Two sessions in different task folders can work independently. There is no global current task to switch.
- **Make scope explicit.** A review stays read-only. Creating a task or subtask requires human authorization. Linking a repository or another workspace does not grant permission to change it.

## How it works

| When an agent needs to… | Where it looks |
| --- | --- |
| Understand the workspace | `workspace-kit.json` identifies the workspace. `AGENTS.md` describes how to work there. |
| Find relevant knowledge | `context/` holds shared background, `domains/` holds specialist guidance, and `skills/` describes reusable methods. |
| Find a domain, skill or tool | [wk find](docs/usage.md#discover-domains-and-capabilities) locates the relevant SKILL.md or AGENTS.md for the agent to read on demand. |
| Resume one task | `task/<id>/TASK.md` holds the goal, scope, progress, and next step. Supporting material stays beside it. |
| Work across codebases | A task can reference several repositories or require a separate checkout. If that checkout is missing, Kit stops before using the shared copy. |

Start with a workspace and one card. Add templates, domain guides, or linked workspaces as needed. Kit locates files and checks structure. The agent follows the relevant guides and evaluates the evidence.

## Examples

- [Minimal workspace](examples/minimal) shows the starting files before any tasks exist. Its sample notes are in Chinese.
- [Editorial review](examples/team-en/task/first-review) shows how to follow a draft back to its source. Ask an agent whether “half the respondents” is accurate. The [survey](examples/team-en/domains/research/survey.md) says 30 of 40 respondents requested examples, out of 60 forms sent.
- [Cross-team handoff](examples/organization) follows a deliverable across four linked workspaces with separate approvals. The example is in Chinese.

[User guide](docs/usage.md) · [Upgrades](docs/usage.md#versions-and-upgrades) · [Migration](docs/usage.md#migration-and-rollback) · [JSON v2](docs/client.md) · [Development and releases](docs/development.md)
