# Development and acceptance

[简体中文](development.zh-CN.md) · [User guide](usage.md) · [Workspace conventions](workspace.md) · [JSON v2](client.md)

Use Go 1.25+ and Git at the source root. No installed wk is required. Users run `wk check` to validate a workspace. Developers run Go directly.

## Where to make changes

Use the [canonical check specification](workspace.zh-CN.md) for `wk check`. Agree on conditions, severity and examples before updating the implementation, examples and regression tests. Keep established rules intact when fixing deviations.

| Location | Responsibility |
| --- | --- |
| [cmd/wk](../cmd/wk) and [internal/i18n](../internal/i18n) | Commands, languages, exit codes and JSON. Scripts consume structured fields. Diagnostics may be translated |
| [internal/workspace](../internal/workspace) | Resolve real paths, workspace and repository identities, task state and references. No global current task. Links grant no permissions |
| [examples](../examples) | One minimal workspace, two language variants and four linked organization workspaces. Keep them usable. Create invalid states in temporary copies |
| [scripts](../scripts) | Run tests, compare builds and inspect archives. Development tools stay out of user workspaces |

Read, preview and write the same header boundaries. Verify revision and source before writing. Locks coordinate wk writers only. After a crash, check for live writers and back up the working state before handling leftover `.wk-write.lock`, `.wk-update.lock` or staging directories.

## How to verify

| Stage | Command from the source root |
| --- | --- |
| Daily | `go test ./...`. Isolate a case with `go test -count=1 ./cmd/wk -run TestParallelTaskWorktrees` |
| Before delivery | `go run ./scripts/check.go -regression` builds a local wk and exercises it through the CLI tests |
| After each development change | The parent agent runs the [subagent cases](../tests/agent-cases.md) with a wk built from the current source. Go checks do not start subagents |
| Concurrency | `go test -race -count=1 ./...`. For a report use `go run ./scripts/check.go -race` on a supported host |
| Compare builds | `go run ./scripts/check.go -compare /path/to/old/wk`. Add `-candidate /path/to/new/wk` to supply an existing candidate |
| Package | `sh scripts/build.sh` on macOS or Linux. A failed pre-release check stops new packages |

`check.go` runs static checks and uncached Go tests. Daily CLI tests call the command implementation directly. The two-process test builds or reuses a real executable. Only CLI tests run against the baseline. Internal tests always describe the current source. Use trusted builds only. Ordinary branch pushes and pull requests do not run checks automatically. The release workflow tests the tagged build.

## Acceptance and maintenance

- **Isolation.** Identical cards in different workspaces must update and archive independently. Verify each task's own branch, revision and worktree. Missing required copies must block fallback.
- **Writes.** Two writers starting from one revision must produce one winner. Compare previews, saved bytes, evidence and archive round trips. Test locks, exclusions, rollback and rejected actions.
- **Handoff.** Check template creation, filters and partial inventories. Follow the organization example through delivery and receipt without transferring permissions. Verify fresh clones contain no local data.
- **Context loading.** Compare each independent subagent’s reads and answer with the case criteria. Mark a case unverified if a fresh session or critical evidence is unavailable. Keep new scenarios and their acceptance criteria in the case file.
- **Adoption and repair.** After changes to guides, hosts or models, misspell the skill prefix, remove the tool description and drop the local ignore rule in a temporary Git copy of team-en. In a fresh session request a workspace review and repair without revealing the defects. Verify a clean recheck and unchanged task materials.

Read the exit code and `tests/.runs/latest.json` (overwritten each run). Match suite and binary hashes. Count leaf cases. Candidate or tool failures block delivery. Compare baseline differences and explain skips, observations and untested platforms. For incomplete summaries, check the original, authorization and warnings.

Keep expectations stable. New features, approved breaking changes or coverage gaps warrant a separate test commit with input, rationale and results for both builds. Extend nearby tests using the same examples. Update the client reference and migration steps when the protocol changes.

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
