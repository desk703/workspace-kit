# Workspace conventions

[简体中文](workspace.zh-CN.md) · [Home](../README.md) · [User guide](usage.md) · [JSON v2](client.md)

Use this reference when creating or reviewing a workspace. **Add directories as you need them.** `wk check` verifies facts it can establish from files. People and agents evaluate the evidence, the quality of the work and the authority to act.

## Workspace boundaries

A [minimal workspace](../examples/minimal) needs a root marker `workspace-kit.json`, working instructions in `AGENTS.md` and a shared `context/` directory. README is optional. Use the root guide to say how to start with `wk`, when to check the workspace and what needs approval.

| Location | Purpose |
| --- | --- |
| `context/` | Shared conventions such as writing style or environment notes. An optional AGENTS.md can guide readers |
| `domains/<id>/AGENTS.md` | Evidence, terms and decisions for a recurring set of questions |
| `skills/<id>/SKILL.md` | A method and its acceptance criteria. Keep scripts specific to the skill here |
| `tools/<id>/AGENTS.md` | What an independent program does, how to use it and when execution is allowed |
| `templates/task/<kind>/` | Starter files for a new task |
| `task/<id>/`, `archive/<id>/` | Active and archived tasks. Each has AGENTS.md and TASK.md |
| `repos/`, `local/` | Source checkouts and runtime data. Organize runtime data as needed |

## Domains and capabilities

**The three directories are peers.** A name associates a capability with a domain. Instructions describe how to use another capability. The task card identifies the domains involved in this particular job.

| Relationship | Example | How it works |
| --- | --- | --- |
| Task → domains | The [card](../examples/team-en/task/first-review/TASK.md) names publishing as Domain and research as Related | wk checks the directories and prioritizes the primary domain, related domains and shared entries |
| Capability → domain | [research-verify](../examples/team-en/skills/research-verify/SKILL.md) matches [research](../examples/team-en/domains/research/AGENTS.md) | The longest whole domain prefix wins. Given order and order-risk, order-risk-review matches order-risk |
| Skill → tool | The skill references [common-ratio](../examples/team-en/tools/common-ratio/AGENTS.md) in its instructions | The agent follows the reference as needed. Several skills can reference one tool. wk neither resolves prose dependencies nor grants execution rights |

IDs use 1–80 lowercase ASCII letters, digits, hyphens or underscores, starting with a letter or digit. Capability IDs without hyphens and `common-<name>` are shared. Other hyphenated capability IDs must match `<existing-domain>-<name>`. If an old `code-review` is a general method, rename it to `common-code-review` and update references.

Discovery inspects immediate subdirectories, skips hidden and excluded entries and rejects links. Start each domain, skill and tool guide with a header closed within the first 4 KiB. Include one top-level `description` line. Keep the native `name` in SKILL.md. wk uses the directory ID. Workspace and task guides need no summary.

```markdown
---
description: Check survey percentages and identify the denominator.
---

Use one decimal place.
```

Summaries display at most 120 characters. If the header is missing or unsupported, the entry retains its path without inferring a summary from prose. Add AGENTS.md to tools that have only a README.

## Tasks and templates

- IDs are unique across active and archived tasks. Children occupy peer directories and carry a Parent reference. Parent chains must be acyclic. Creating a task or child requires explicit human authorization. Archiving preserves the status and moves only the selected task. Restore an archived task before editing.
- The [card header](../examples/team-en/task/first-review/TASK.md) ends at the first flush-left second-level heading or code fence. Title, Status and Kind are required. Write each field once at the left margin. Comments do not set fields. Optional fields are Next, Owner, Parent, Domain, Related, Repos and Task Copies. Chinese equivalents work too. States are planned, active, blocked, review and done. Limits are 64 KiB for the header and 16 MiB for the card.
- Record handoff information under the level-two headings Goal, Scope and authorization, and Current work. If authorization is absent, duplicated, too long or mixed with code, quotes or complex comments, check the original card. Never infer permission from a next step.
- The general default creates the two entry files. Dev adds docs, repos, test and local. Debug adds docs, test and local. Research adds docs, output and local. Optional directories can be absent. Generated local folders include ignore rules.
- A [custom template](../examples/team-en/templates/task/article) needs TASK.md with a title and planned status. An optional AGENTS.md extends the default instructions. Ordinary UTF-8 files are copied with `<task-id>` substitution. List empty directories in directories.txt. Limits are 512 entries, 64 KiB per file and 4 MiB total. Links, hidden or excluded entries, nested workspace markers and escaping paths are rejected. Templates run no scripts.
- A same-name template replaces a built-in starting point. Existing tasks stay unchanged. Preview, validation and creation check parents, domains, repository registrations and required copies. Checkouts can follow later.

## Sharing and isolation

The shared id identifies a workspace. Its display name may change. Link paths are relative to the workspace root. Only the target marker and ID are verified. A link does not import tasks, capabilities or permissions.

```json
{"schemaVersion":2,"id":"studio","name":"Studio","links":{"notes":{"id":"notes","path":"../notes"}},"exclude":["tmp*","private"]}
```

Use `workspace-kit.local.json` for personal overrides such as `{"repositories":{"api":"../local-api"},"links":{"notes":"../my-notes"}}`. Keys must already be registered. Shared and local exclude lists combine. Patterns use case-sensitive Go `path.Match` on individual names at any depth, without separators. After loading configuration, wk skips protected entries in listings and rejects direct access. Host, Git and external tools have their own access controls.

- A task declaring Repos can use `repos/api` or a local mapping. Task Copies must be a subset of Repos. A required copy selects only `task/<id>/repos/api`. Missing, undeclared or legacy singular checkouts block safe selection.
- Use the [example ignore rules](../examples/minimal/.gitignore) for local mappings and the `local/` and `repos/` directories at the root and under active and archived tasks. Clones keep independent data. People sharing a checkout share its files. Git ignore rules provide no access control.

## Checks and repairs

When taking over or restructuring a workspace, run `wk check --json`. Read the paths, codes and suggestions. Make only authorized changes, then repeat the same check. Warnings alone pass. Kit never applies a fix.

| Finding | Severity | Response |
| --- | --- | --- |
| Missing guide `discovery.guide`, unknown prefix `capability.unknown-domain` or broken task or template reference | Error | Check intent and restore the guide or correct names and references. Avoid inventing a domain just to clear an error |
| Missing or invalid description `discovery.description` | Warning | Correct the header |
| Missing material linked from a card `task.material` | Warning | Check the link or confirm a future deliverable. Only simple links under docs, test, output and local are checked, without recursive traversal |
| Local path exposed to Git `local.ignore` | Warning | Check shared rules and local overrides |
| Local data already tracked `local.tracked` | Error | Review the index privately. Obtain approval before untracking files and keep local copies |

The last two checks require `wk check --git --json` in a Git worktree. It also verifies registered checkouts and copies used by active tasks. Global ignore rules can differ across machines. Verify the shared rules in a fresh clone. Review and select external checks separately.
