# Built-in guides and authoring standards

[简体中文](guide.zh-CN.md) · [Usage](usage.md) · [Workspace conventions](workspace.md) · [JSON v2](client.md)

Run `wk guide` in any directory for the index. To add a tool, read just `wk guide tool`. The following links point to the exact pages shipped with the program.

| Topic | When to use it | Relevant checks |
| --- | --- | --- |
| [workspace](../crates/wk-cli/guides/workspace.md) | Set up a workspace and its entry point | [Workspace boundaries](workspace.md#workspace-boundaries) |
| [context](../crates/wk-cli/guides/context.md) | Organize shared knowledge | [Entry files](workspace.md#agentsmd-and-skillmd) |
| [domain](../crates/wk-cli/guides/domain.md) | Define the evidence behind a decision | [Domains and capabilities](workspace.md#domains-and-capabilities) |
| [skill](../crates/wk-cli/guides/skill.md) | Write a reusable method | [Entry files](workspace.md#agentsmd-and-skillmd) |
| [tool](../crates/wk-cli/guides/tool.md) | Connect an independently usable tool | [Domains and capabilities](workspace.md#domains-and-capabilities) |
| [task](../crates/wk-cli/guides/task.md) | Create and hand off a task | [Tasks and templates](workspace.md#tasks-and-templates) |
| [local](../crates/wk-cli/guides/local.md) | Isolate machine paths and runtime data | [Sharing and isolation](workspace.md#sharing-and-isolation) |

## Scope

The [Chinese workspace specification](workspace.zh-CN.md) alone defines `wk check`. Errors fail validation and warnings flag risks. Teams choose which recommendations to adopt. Omitting one produces no additional diagnostic. Reading a guide grants no permission to act.

These standards apply to guide authors in the Kit repository. Workspaces are free to organize their own material and can omit these sections.

## Writing each topic

1. **Purpose.** Use a first-line Markdown title that describes the job in the index. Open with a short paragraph distinguishing the object from related ones.
2. **Checks.** Summarize the relevant rules linked above. Distinguish errors, warnings and unchecked behavior. Change the specification first when rules change.
3. **Recommendations.** Give a minimal approach, its conditions and common pitfalls. Distinguish preparation and use of external programs, including separate permissions. Avoid assuming a particular team toolchain.
4. **Example.** Name the relative file and prerequisites. Provide a single copyable, fictional file in a fenced markdown block. Reuse the editorial example and omit real data or credentials.
5. **Verify.** Include read-only checks, expected results and any remaining judgment calls. State the necessary authorization for examples that perform actions.

## Verification

- Maintain the [English and Chinese sources](../crates/wk-cli/guides) together. When adding a topic, update the [built-in index](../crates/wk-cli/src/guide.rs), both versions of this page and the [regression cases](../crates/wk-cli/tests/queries/guide.rs). The compiler embeds the source pages directly.
- The [development suite](development.md) checks topic and section coverage, example commands in both languages, text and JSON, offline use and errors. Test examples in temporary workspaces for discovery and handoff. Review meaning and permission boundaries manually.
- Use [independent agent cases](../tests/agent-cases.md) to verify discovery in new and existing workspaces. Give only the user goal without hinting at commands or answers.
