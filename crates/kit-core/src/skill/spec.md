# Write a reusable method

A skill explains when to use a process, how to decide and what counts as completion. Domains provide the basis for judgment and tools handle independent operations.

## Checks

Maintain one intact [Agent Skills](https://agentskills.io/specification) package in `skills/<name>/`. A missing regular SKILL.md is an error. Put YAML between two --- lines, followed by Markdown. Required name matches the directory and contains 1–64 Unicode lowercase or uncased letters, digits and hyphens. Avoid consecutive, leading and trailing hyphens. Required description is 1–1024 characters of nonblank text describing purpose and triggers. Multiline text is supported.

Preserve optional license, compatibility (1–500 characters), allowed-tools (experimental, space-separated) strings and metadata (string map). Name, description and metadata issues warn with skill.name, discovery.description and skill.metadata respectively. The directory remains discoverable. Only the header is parsed, up to 1 MiB. Keep scripts/, references/, assets/ and other resources, using relative references on demand. Kit follows skills-ref for NFKC name comparison and warns about extra top-level fields. Keep portable extensions in metadata. If IDs normalize to the same name, check each original path before choosing a package. The host controls loading and activation. Discovery and metadata grant no execution permission.

Association is optional. Reserve common- for shared skills and prefer the longest known whole prefix. With order and order-risk, order-risk-review maps to the latter. A pdf-extract skill works without pdf. Review collisions, ambiguities and spelling before changing legacy names or references.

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

Check the entry with `wk find research-verify --kind skill --json` and `wk check --json`. With permission, try a complete input and one with missing evidence to verify when to stop.
