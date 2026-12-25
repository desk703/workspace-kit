# Workspace Kit

English · [简体中文](README.zh-CN.md)

**Give the next person or agent a place to pick up the work.** Workspace Kit keeps the record in local Markdown files. A small CLI, `wk`, helps agents find the current task, relevant knowledge and reusable methods. Share the files through Git without running a service.

[Quick start](#quick-start) · [Core concepts](#core-concepts) · [How domains work together](#how-domains-work-together) · [Workspace conventions](docs/workspace.md)

## Quick start

[Install wk](docs/usage.md#install-wk) and open an empty directory in an agent that can edit files and run commands. Give these prompts to two separate sessions.

**First session — leave a record**

> Use wk to initialize a workspace named Studio here and create a development task called export. Record the goal of exporting orders to CSV, the next step of confirming column names, and the scope of planning only. Don't write code yet.

**Second session — resume from the task folder**

Start a fresh session in `task/export/` without pasting the previous conversation.

> Run wk and read the original task card. What are we trying to do, what is still undecided, and what am I allowing you to do? Answer without editing files.

Compare the answer with `task/export/TASK.md`. The new session should know the column names are undecided and only planning is authorized.

## Core concepts

Some information matters for one delivery. Other decisions will shape how a team handles similar work for years. **Ask who will need this again to decide where to keep it.**

| Who needs it next? | What should carry over? | Where it lives |
| --- | --- | --- |
| Whoever resumes this work | Goal, scope, progress, evidence and next step | Task card and supporting files |
| Anyone facing the same specialist question | Definitions, sources, decisions and when they apply | Domain |
| People working across several domains | Common ground such as citation style or environment notes | Context |
| Anyone starting a similar task | Initial card, files and directories | Template |
| Anyone repeating a workflow | Decision steps, cautions and acceptance criteria | Skill |
| Anyone using the same operation in different workflows | An independently maintained program | Tool |
| Whoever uses this checkout | Personal path mappings, caches and databases | Local configuration and `local/` |

Start with one card. When a decision or procedure proves useful beyond that task, give it a shared home and link future work to the same source.

## How domains work together

[Chapter two](examples/team-en/task/first-review/docs/draft.md) says half the respondents requested more examples. Reviewing that claim raises two independent questions. **Which count belongs in the denominator? Does this review authorize publication?**

**Group recurring questions that share evidence and rules into a domain.** Several articles can cite one survey while publication policy evolves independently. The primary domain frames the deliverable. Related domains supply additional expertise.

| Role on the [review card](examples/team-en/task/first-review/TASK.md) | Question this domain answers |
| --- | --- |
| Primary domain [publishing](examples/team-en/domains/publishing/AGENTS.md) | What can we deliver? An internal recommendation. Publication needs separate approval. |
| Related domain [research](examples/team-en/domains/research/AGENTS.md) | Who counts as a respondent? The [survey](examples/team-en/domains/research/survey.md) records 60 forms sent, 40 returned and 30 requests for examples. |

The [verification skill](examples/team-en/skills/research-verify/SKILL.md) distinguishes responses from invitations. The [shared ratio tool](examples/team-en/tools/common-ratio/AGENTS.md) explains how to label the denominator. The editor can now suggest “Of the 40 respondents, 30 (75.0%) requested more examples.” Dividing 30 by 60 answers a different question.

**`domains/`, `skills/` and `tools/` are peers.** The prefix associates `research-verify` with research. The skill references `common-ratio` in its instructions. Other domains can use the same tool with their own rules for choosing a denominator.

## Progressive disclosure

1. **Locate the work.** The root [AGENTS.md](examples/team-en/AGENTS.md) directs the agent to run `wk`. The root gives an overview. A task directory selects that task. Two sessions can work on different tasks independently.
2. **Choose what to read.** `wk` previews up to six entries. Inside a task it prioritizes the primary domain, related domains and shared capabilities. Use `wk find` to search names and summaries across the workspace.
3. **Verify the details.** The agent opens the guides and evidence it needs. Discovering a tool grants no permission to run it.

## Commands for handoff

`wk` and `wk find` are read-only. In a task folder, `wk --json` gives the agent a card path and revision to verify against the original. Preview a task update with `--dry-run` and apply it with `--if-match` to protect another person's changes.

After authorized work, record decisions, evidence and the next step on the original card. Teams can share selected tasks and long-lived knowledge through Git while each clone keeps its own runtime data. Tasks spanning repositories can require isolated checkouts.

## Conventions and checks

When taking over or restructuring a workspace, the agent runs `wk check`, reviews the findings, makes authorized repairs and checks again. For example, wk can flag the unknown domain in a misspelled `reserch-verify`. **A person or agent still has to verify the survey claim against the source.**

[Minimal workspace](examples/minimal) · [Editorial review](examples/team-en) · [Cross-team handoff](examples/organization) (in Chinese)

[User guide](docs/usage.md) · [Workspace conventions](docs/workspace.md) · [JSON v2](docs/client.md) · [Development and releases](docs/development.md)
