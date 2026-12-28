# Connect an independently usable tool

A tool performs a repeatable operation. Commit its guide with the workspace so it can be found before installation. A skill can coordinate several tools.

## Checks

The workspace specification requires a regular `tools/<id>/AGENTS.md`. Shared IDs use no hyphen or begin with common-. Domain tools use an existing domain ID, a hyphen and a valid suffix. Missing entries and invalid prefixes are independent errors and can occur together. Close the header within the first 4096 bytes. A missing or invalid single-line description triggers a warning. Checks neither require installation scripts nor run tools.

## Recommendations

Check `wk find --kind tool` for overlap. Use familiar actions and objects in the description. Cover supported platforms, dependencies, native commands and help, outputs and failures. Distinguish queries from writes.

If installation is needed, explain how to distinguish a missing tool, a version mismatch and missing login. Give a trusted source, pinned version, integrity check, destination and recovery steps. Prefer isolation under local/ and reuse a verified installation. Review external commands before authorized execution. Confirm permissions for setup and business operations separately. Avoid reinstalling after a login failure. Tools that need no setup can skip these steps.

## Example

Describe a bundled script in tools/common-ratio/AGENTS.md.

```markdown
---
description: Convert a count and total to a percentage with a labeled denominator.
---

Manual calculation is fine. With permission and POSIX awk, run from the workspace root
`awk -v count=3 -v total=4 -f tools/common-ratio/ratio.awk`.
Expect 3/4 (75.0%). For a zero total, stop and report an undefined ratio.
```

## Verify

Check the entry with `wk find common-ratio --kind tool --json` and `wk check --json`. After authorized setup, recheck the version. Verify the exit status and actual result on a small authorized example.
