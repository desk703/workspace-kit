# Define the evidence behind a decision

A domain explains which definitions, rules and evidence apply to a class of problems. Put recurring steps in a skill and independent operations in a tool.

## Checks

The workspace specification requires a valid ID, a real `domains/<id>/` directory and a regular AGENTS.md. A missing entry is an error. A missing or invalid single-line description is a warning. Close the header within the first 4096 bytes.

## Recommendations

Check `wk find --kind domain` for existing coverage. Organize around a question, explain the scope and authority of sources, and say how to resolve conflicts. Reference methods by relative path and avoid copying source material. A task can name a primary domain and related domains.

## Example

Explain the survey population in domains/research/AGENTS.md.

```markdown
---
description: Verify original survey records and populations.
---

Check the date and invitation count in survey.md before citing a survey.
If the response count is missing, pause and ask the survey owner.
```

## Verify

Run `wk find research --kind domain --json` and `wk check --json`. Confirm separately that the cited evidence supports the decision.
