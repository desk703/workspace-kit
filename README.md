# Workspace Kit

English · [简体中文](README.zh-CN.md)

**Hand off work to a new agent without replaying yesterday’s conversation.** Workspace Kit keeps tasks, knowledge and reusable methods in local files. The `wk` CLI locates work from the current directory, points to relevant instructions and checks structure and references. Share selected files through Git without an extra service.

[Install wk](docs/usage.md#install-wk) · [Directories and commands](docs/usage.md) · [Design decisions](docs/design.md)

## Quick start

Try a read-only handoff in this repository. With `wk` installed, run these commands from the repository root.

```sh
cd examples/team-en/task/first-review/docs
wk
wk task show
wk find survey
```

Even from `docs/`, `wk` locates the nearest workspace and the current task. Compare the result with the [original card](examples/team-en/task/first-review/TASK.md). The next step is to check the numbers in chapter two. The reviewer may check sources and recommend changes. Publication requires approval. For a status question, stop here.

To verify the figure, follow the [research domain](examples/team-en/domains/research/AGENTS.md) to the [verification skill](examples/team-en/skills/research-verify/SKILL.md) and [survey record](examples/team-en/domains/research/survey.md). Of 60 forms sent, 40 came back and 30 requested examples. The draft refers to respondents, so the denominator is 40. A tool can calculate the percentage. The source determines which population to count.

## Core concepts

Ask what the next assignment can reuse when deciding where a fact belongs.

| Concept | Question | Editorial example |
| --- | --- | --- |
| Workspace | Where do people and agents collaborate and which rules apply? | The [studio](examples/team-en) has its own identity, entry point and conventions |
| Context | What do all domains share? | [Include dates and denominators](examples/team-en/context/voice.md) |
| Domain | What evidence and rules govern this question? | Publishing governs release permissions. Research defines the population |
| Skill | How do we repeat and verify this work? | Check counts, denominators and citations |
| Tool | Which operation can we reuse independently? | [Convert a count and total into a percentage](examples/team-en/tools/common-ratio/AGENTS.md) |
| Task | What is due, what is authorized and where did we stop? | Findings, evidence and next steps for the first issue |

A task can draw on several domains, which can share tools. Record authorized progress on the task card. Move recurring decision rules and methods into domains and skills as the need emerges.

## Where to go next

| Goal | Start here |
| --- | --- |
| Set up or join a workspace, write `AGENTS.md` or choose a command | [User guide](docs/usage.md) · [Minimal workspace](examples/minimal) · [Cross-team handoff](examples/organization) |
| Resolve a `wk check` finding | [Workspace conventions](docs/workspace.md) |
| Integrate a script or Rust client | [JSON v2 and client behavior](docs/client.md) · [kit-core](crates/kit-core) |
| Understand trade-offs, propose changes or verify the implementation | [Design decisions and open questions](docs/design.md) · [Development and verification](docs/development.md) |
