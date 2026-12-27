# Write a reusable method

A skill explains when to use a process, how to decide and what counts as completion. Domains provide the basis for judgment and tools handle independent operations.

## Checks

The workspace specification requires a regular `skills/<id>/SKILL.md`. Shared IDs use no hyphen or begin with common-. Otherwise use an existing domain ID, a hyphen and a valid suffix. Missing entries and invalid domain prefixes are errors. Close the header within the first 4096 bytes. A missing or invalid single-line description or a recognized name differing from the ID triggers a warning.

## Recommendations

Look for overlap with `wk find --kind skill`. State inputs, decisions, stopping conditions and evidence to deliver. Reference domain and tool guides as needed. Avoid copying CLI help or assuming permission to execute.

## Example

With a research domain in place, describe the method in skills/research-verify/SKILL.md.

```markdown
---
name: research-verify
description: Check survey percentages against the original counts.
---

Follow domains/research/AGENTS.md to verify counts. Stop and report any missing denominator.
Use tools/common-ratio/AGENTS.md for notation. Suggest a revision with a source.
```

## Verify

Check the entry with `wk find research-verify --kind skill --json` and `wk check --json`. Try a complete input and one with missing evidence to verify when to stop.
