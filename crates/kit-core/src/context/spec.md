# Organize shared knowledge

Keep terminology, writing conventions and environment notes used across domains in context/. Leave decisions specific to one job on its task card.

## Checks

The workspace specification requires a real context/ directory. A missing or invalid directory is an error. The optional context/AGENTS.md needs no header. Accuracy is outside these checks.

## Recommendations

Identify documents by relative path. Follow the root guide or references. Context stays outside `wk find`. Answer one recurring question per file and state its scope and source. Add a short navigation guide as material grows. Keep specialized decisions in domains/ and personal paths local.

## Example

Use context/voice.md for shared writing conventions.

```markdown
# Reporting numbers

On first use of a percentage in public copy, give the count, total and population.
Use the relevant domain's original records to determine the survey definition.
```

## Verify

Run `wk check --json` for structure, then follow a real reference to confirm the definition and its source.
