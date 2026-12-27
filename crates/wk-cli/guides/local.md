# Isolate machine paths and runtime data

Keep runtime data under local/ and private task material under `task/<id>/local/`. Reserve workspace-kit.local.json for local mappings and exclusions.

## Checks

The workspace specification requires a real local/ directory when present. Local mappings can override only registered repositories and workspace links. Default checks skip local contents. With authorized Git checks, tracked local material is an error and missing ignore rules are warnings.

## Recommendations

Separate caches and outputs by purpose. Keep personal absolute paths and credentials out of shared cards. Git ignore rules cannot restrict access or undo tracking. Confirm permission before handling sensitive data or changing tracking.

## Example

Keep a temporary calculation note in local/review/notes.md.

```markdown
# Trial calculation

The local cache can be regenerated. Only copy verified conclusions to a task card approved for sharing.
```

## Verify

Start with `wk check --json`. With permission, run `wk check --git --json` to verify isolation. A local.skipped finding leaves Git status unverified.
