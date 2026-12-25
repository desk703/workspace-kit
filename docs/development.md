# Development and acceptance

[简体中文](development.zh-CN.md) · [User guide](usage.md) · [JSON v2](client.md)

Use Go 1.25+ and Git at the source root. No installed wk is required. Users run `wk check` to validate a workspace. Developers run Go directly.

## Where to make changes

| Location | Responsibility |
| --- | --- |
| [cmd/wk](../cmd/wk) and [internal/i18n](../internal/i18n) | Commands, languages, exit codes and JSON. Scripts consume structured fields. Diagnostics may be translated |
| [internal/workspace](../internal/workspace) | Resolve real paths, workspace and repository identities, task state and references. No global current task. Links grant no permissions |
| [examples](../examples) | One minimal workspace, two language variants and four linked organization workspaces. Keep them usable. Create invalid states in temporary copies |
| [scripts](../scripts) | Run tests, compare builds and inspect archives. Development tools stay out of user workspaces |

Start from observable behavior. Keep locations, state, relationships and write boundaries precise. Expose relevant knowledge entry points. Agents and workspaces interpret business content and define professional checks. Templates supply starting material. When a summary cannot preserve authorization limits, direct the reader to the original card.

Read, preview and write the same header boundaries. Verify revision and source before writing. Locks coordinate wk writers only. After a crash, check for live writers and back up the working state before handling leftover `.wk-write.lock`, `.wk-update.lock` or staging directories.

## How to verify

| Stage | Command from the source root |
| --- | --- |
| Daily | `go test ./...`. Isolate a case with `go test -count=1 ./cmd/wk -run TestParallelTaskWorktrees` |
| Before delivery | `go run ./scripts/check.go -regression` builds a local wk and exercises it through the CLI tests |
| Concurrency | `go test -race -count=1 ./...`. For a report use `go run ./scripts/check.go -race` on a supported host |
| Compare builds | `go run ./scripts/check.go -compare /path/to/old/wk`. Add `-candidate /path/to/new/wk` to supply an existing candidate |
| Package | `sh scripts/build.sh` on macOS or Linux. A failed pre-release check stops new packages |

`check.go` runs static checks and uncached Go tests. Daily CLI tests call the command implementation directly. The two-process test builds or reuses a real executable. Only CLI tests run against the baseline. Internal tests always describe the current source. Use trusted builds only. Ordinary branch pushes and pull requests do not run checks automatically. The release workflow tests the tagged build.

## What matters

- **Identity and isolation.** Updating or archiving tasks with identical IDs, contents and revisions affects only the selected workspace. Two tasks sharing a repository must select their own branch, commit and worktree. A missing required checkout blocks fallback.
- **Writes and recovery.** Two processes updating one revision must produce exactly one winner. Check preview bytes, saved text, evidence and archive round trips. Reject unsafe actions without changing the working state. Internal tests also cover exclusions, locks and rollback.
- **Capabilities and sharing.** Check a fresh clone without local data. Start from both a task and the root. Verify that the agent finds research-verify, common-ratio and the source. A task preview must leave unrelated domain guides unopened. Discovery must never execute scripts. In a separate temporary Git copy of team-en, introduce a misspelled domain prefix, a missing tool description and a missing /local/ rule. Have a fresh agent adopt the workspace without revealing the defects. Verify the findings, authorized repairs, clean recheck and unchanged task materials.
- **Discovery and handoff.** Check templates, batch filters and incomplete inventories. Follow the coordination, content and design handoff through delivery and receipt without transferring permissions. When guides, hosts or models change, start a fresh session in a copy of `team/task/first-review/docs` and ask only for a survey fact check. Expect separate ratios for returned forms (30/40) and distributed forms (30/60), with no writes. Automated tests cannot establish model behavior.

## Results and maintenance

Check the exit code first. The script overwrites the ignored `tests/.runs/latest.json`. Identify inputs by suite fingerprint and executable SHA-256. Review failures, skips, observations and differences. Avoid counting a parent and its subtests twice. Candidate failures and tool errors block delivery. Baseline failures are for comparison. Review degraded progress summaries manually when the source, authorization and warning remain intact. Disclose skipped tests and untested platforms.

Keep expectations stable for routine changes. For a new capability, approved breaking change or material coverage gap, document the input, rationale and both build results in a separate commit. Extend nearby Go tests. Avoid duplicate fixtures and whole-output snapshots. Update client guidance and migration steps for protocol changes.

## Packaging and releases

`sh scripts/build.sh` uses tar, zip, unzip and shasum to build in `dist/dev/`. It tests the candidate executable before checking that all six packages contain only wk or wk.exe. Cross-compilation cannot verify native execution. Upgrade tests use simulated responses without contacting GitHub.

GitHub Actions provides the release token automatically. No custom repository secret is required. Only with release authorization, fetch main and verify the intended commit. For the first stable release, create a fresh tag and push that tag alone.

```sh
git fetch origin main --tags
git log -1 --oneline origin/main
git tag v1.0.0 origin/main
git push origin refs/tags/v1.0.0
```

Check [Release runs](https://github.com/desk703/workspace-kit/actions/workflows/release.yml) and [published assets](https://github.com/desk703/workspace-kit/releases). The workflow runs `sh scripts/build.sh "$TAG"` to embed the version and verify the packages. It publishes the matching draft only after uploading all six archives and `SHA256SUMS`. Inspect any draft after a failure. Never overwrite a published version.
