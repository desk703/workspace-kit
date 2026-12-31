# Workspace Kit

English · [简体中文](README.zh-CN.md)

**A lightweight workspace for AI agents that evolves with your team.**

Keep knowledge, capabilities and tasks in a workspace that different people and agents can understand, reuse and continue. Workspace Kit combines file conventions with a small CLI, `wk`. It works with local files and Git without an extra service.

| Design principle | What it means in practice |
| --- | --- |
| **Local First** | Keep work in readable, editable files. Share changes and track their history with Git. |
| **Domain Driven** | Organize knowledge around recurring questions and connect it to relevant methods and tools. |
| **Progressive Disclosure** | Discover what is available, understand what matters, then read the sources you need. |
| **Continuous Work** | Resume tasks, build on past decisions and reuse capabilities across sessions. |
| **Agent Friendly** | Kit locates files and checks structure. Agents interpret evidence, make judgments and act within scope. |

[Quick start](#quick-start) · [Core concepts](#core-concepts) · [Domain-driven organization](#domain-driven-organization) · [Progressive disclosure](#progressive-disclosure) · [Continuous work and collaboration](#continuous-work-and-collaboration) · [Agent-friendly CLI](#agent-friendly-cli) · [Validation and evolution](#validation-and-evolution)

## Quick start

[Install wk](docs/usage.md#install-wk) and open an empty directory in an agent that can edit files and run commands. Give these prompts to two separate sessions.

**First session — leave a record**

> Use wk to initialize a workspace named Studio here and create a development task called export. Record the goal of exporting orders to CSV, the next step of confirming column names, and the scope of planning only. Don't write code yet.

**Second session — resume from the task folder**

Start a fresh session in `task/export/` without pasting the previous conversation.

> Run wk and read the original task card. What are we trying to do, what is still undecided, and what am I allowing you to do? Answer without editing files.

Compare the answer with `task/export/TASK.md`. The new session should know the column names are undecided and only planning is authorized.

## Core concepts

**Tasks drive individual pieces of work. Knowledge and capabilities accumulate across tasks.** A task card preserves the evidence and decisions for one delivery. When other tasks need that experience, the team can document the reasoning and turn repeated steps into reusable methods and tools.

| Layer | Object | Question it answers | Scope |
| --- | --- | --- | --- |
| Collaboration | Workspace | Which knowledge, capabilities and tasks belong together? | This workspace |
| Knowledge | Context | What conventions, terminology and environment notes does the team share? | The whole workspace |
| Knowledge | Domain | How do we decide a specialist question, and on what evidence? | Tasks involving that domain |
| Capabilities | Skill | What steps, decisions and acceptance criteria guide the work? | A recurring workflow |
| Capabilities | Tool | What operation can run independently and repeatedly? | Multiple workflows or domains |
| Work | Todo | What needs attention and what progress or results have we recorded? | `todo/<id>.md` in this workspace |
| Work | Task | What are we delivering, what is authorized and where did we stop? | One assignment and its handoffs |
| Environment | Local | Where do personal path mappings, caches and runtime data belong? | This checkout |

Repo is a registered external resource. Local isolates machine data. Configuration belongs to the workspace and archiving belongs to the task lifecycle.

Start with one card. A refund review can leave its verdict on the card, record general eligibility rules in the order domain, capture the review procedure in a skill and maintain the order lookup program as a separate tool.

## Domain-driven organization

**A domain groups questions that share knowledge, evidence and decision rules.** When the same term means different things across a team, the domain tells an agent which definitions and sources apply.

Consider a support request asking whether an order can be refunded. Canceling an order, getting a payment provider to accept a refund and confirming settlement are distinct decisions. One task can name `order` as its primary domain and draw on three related domains.

| Domain | Questions it answers |
| --- | --- |
| Order | Does the order state allow a refund? How much is eligible? |
| Payment | Can the original payment method receive the refund? How does the provider confirm it? |
| Finance | How do we record the refund and reconcile it with provider statements? |
| Risk | Which cases require manual review? |

Each domain can evolve independently. A change to provider rules can be documented once in payment and reused by refund, cancellation and reconciliation tasks.

**`domains/`, `skills/` and `tools/` are peer directories at the workspace root.** The arrows below show associations and references.

```mermaid
flowchart LR
    T["Task · Refund review"] -->|primary domain| O["Domain · order"]
    T -->|related domain| P["Domain · payment"]
    T -->|related domain| F["Domain · finance"]
    T -->|related domain| R["Domain · risk"]
    S["Skill · order-review"] -->|name prefix| O
    Q["Tool · order-query"] -->|name prefix| O
    S -->|references| Q
    S -->|references| C["Tool · common-export"]
    A["Skill · finance-reconcile"] -->|name prefix| F
    A -->|references| C
```

A task selects domains in its card header. Tools use name prefixes to associate with domains. Standard skills can use a known prefix or stand alone. A skill can reference several tools in its instructions, and skills across domains can share the same tool.

## Progressive disclosure

As a workspace grows, each task usually needs only a fraction of its contents. The root [AGENTS.md](examples/team-en/AGENTS.md) directs the agent to run `wk` first. Inside a task, `wk` prioritizes the primary domain, related domains and shared capabilities.

| Stage | What the agent learns | How |
| --- | --- | --- |
| Discover | Current task, relevant domains, capability names, summaries and paths | `wk` previews up to six entries. Search further with `wk find` |
| Understand | Domain conventions, decision steps and tool usage | Read the relevant AGENTS.md, SKILL.md and original task card |
| Execute | Evidence, code and runtime inputs | Follow references to sources and confirm permission before acting |

In the [editorial example](examples/team-en/task/first-review), a publishing task leads to a research [verification skill](examples/team-en/skills/research-verify/SKILL.md). The [ratio guide](examples/team-en/tools/common-ratio/AGENTS.md) and [original survey](examples/team-en/domains/research/survey.md) help the agent choose between 60 forms sent and 40 returned as the denominator.

## Continuous work and collaboration

**Agents can change while the workspace persists.** Every handoff starts with the task card.

```text
Agent A → Record goal and scope → Work and update the card → Agent B resumes
                                            ↓
                              Reusable knowledge, skills and tools
```

1. Record the goal, scope and next step when creating a task. The working directory selects the current task so two sessions can work independently.
2. After authorized work, write decisions, evidence, results and remaining work back to the same card. The next person or agent runs `wk` in the task directory and checks the card before continuing.
3. Share selected tasks, archives, text materials, knowledge and capabilities through Git. For code, use `wk task snapshot <id>` with permission to record commits and `wk repo status --task <id>` to [compare on another machine](docs/usage.md#continue-on-another-machine). Each clone can map personal paths in `workspace-kit.local.json` and keep runtime data in `local/`.

The [cross-team example](examples/organization) follows a delivery across four workspaces. Each team confirms its own permissions.

## Agent-friendly CLI

Commands follow the questions an agent needs to answer as work progresses.

| Command | Question |
| --- | --- |
| `wk` | Where am I? What is the current goal and scope? |
| `wk find` | Which domains, skills and tools are available? |
| [`wk <type>`](docs/usage.md#type-specifications) | What practices and examples can help me create or change a workspace object? |
| [`wk todo`](docs/usage.md#local-todos) | How do I capture a local Todo, record progress or turn it into a task? |
| `wk task` | How do I create, advance and resume a task? |
| `wk repo` | Where are the source repositories and task-specific checkouts? |
| `wk workspace` | How do I initialize a workspace and link to others? |
| `wk check` | Which conventions need attention and what might fix them? |

Discovery and queries are read-only by default. Agents can request structured results with `--json`, preview task updates with `--dry-run` and use `--if-match` to protect another person's changes.

## Validation and evolution

[Workspace conventions](docs/workspace.md) cover directory roles, naming, entry files, relationships and sharing boundaries. Agents can follow the same process when taking over an existing workspace or adapting it after a Kit upgrade.

```text
wk check --json → Review codes, paths and suggestions → Make authorized repairs → Check again
```

For example, if someone misspells the tool `order-query` as `oder-query`, wk can flag the unknown domain. The agent checks the existing rules and references before correcting the typo and rerunning the check. Deciding whether a particular refund qualifies still requires domain rules and evidence.

For existing workspaces, review the [breaking changes](docs/usage.md#upgrading-existing-workspaces). Task classification only changes the Kind field. Choose additional materials and steps explicitly.

Build from source with `cargo build --release --locked -p wk-cli`. Rust applications can also pass an absolute workspace path directly to [kit-core](crates/kit-core).

[Minimal workspace](examples/minimal) · [User guide](docs/usage.md) · [Workspace conventions](docs/workspace.md) · [JSON v2](docs/client.md) · [Development and releases](docs/development.md) · [Design decisions](docs/design.md) · [Architecture](docs/architecture.md)
