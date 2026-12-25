# Maintaining Workspace Kit

**English** · [简体中文](maintenance.zh-CN.md) · [Home](../README.md)

Desk 703 maintains the CLI, file formats, compatibility tests, and releases. Start with the repository's [AGENTS.md](../AGENTS.md).

Each project chooses a version and maintains its own workflows, professional materials, templates, skills, and acceptance criteria. For a change that several projects could use, start with a minimal, shareable example and the expected JSON. Keep real workspaces, internal policies, personal tasks, machine paths, and credentials out of tests.

## Repository layout

| Path | Responsibility |
| --- | --- |
| `internal/workspace` | File access within a workspace, fixed layout and local mappings, task summaries, file creation, and external checks |
| `internal/i18n` | Language selection for built-in messages and diagnostics that preserve error chains |
| `cmd/wk` | CLI arguments, version reporting, output, and exit codes |
| `examples/team-en`, `examples/team` | Self-contained English and Chinese examples with flat tasks and an article template |
| `docs` | [Commands and configuration](usage.md), [JSON v2 client integration](client.md), and maintenance notes |
| [Development regression suite](../tests/regression/README.md) | Fixed workspaces and public CLI tests shared across versions |
| `scripts/check.go` | Static analysis, unit tests, and example runs on the current OS |
| `scripts/build.sh` | Checks, cross-compilation, and archive verification on macOS or Linux |

The Go core uses the standard library. Projects can add checks in their preferred language by declaring argument arrays in JSON. Workspace Kit has no background service, global project registry, or automatic updater.

## Making and checking changes

Create a branch from the commit you want to work on. Write commit titles and bodies in Chinese. Update examples and compatibility tests whenever the workflow configuration or output contract changes. For a new CLI version, update `Version` in `internal/workspace/config.go`. For a breaking protocol change, assign a new schema version and document how to migrate and roll back.

Use Go 1.25 or later at the repository root. Run checks and packaging locally. Pushing a commit or opening a pull request does not start GitHub Actions.

| Task | With wk installed | From source |
| --- | --- | --- |
| Verify on the current platform, including Windows PowerShell | `wk check run verify` | `go run ./scripts/check.go` |
| Full pre-release checks on macOS or Linux | `wk check run regression` | `go run ./scripts/check.go -regression` |
| Full checks and packaging on macOS or Linux | `wk check run package` | `sh scripts/build.sh` |

Verification runs `go vet`, uncached unit tests, then `wk` and `wk check` on all seven example workspaces. It stops at the first failure. Full regression uses the executable just built from this checkout. It requires Python 3.10+ (`python3`), Git 2.30+ and symlink support. Check this run’s exit status and observations before reading `tests/regression/.runs/latest.json`. An early failure may leave an older report. The source checkout exposes the check. Building a single executable, installing it and running it require no regression tools.

Keep the suite fixed for routine changes. To compare trusted builds directly, run `python3 -B tests/regression/run.py ./new/wk --compare ./old/wk` from the source root. Investigate every candidate failure, including failures shared by both builds. Review observations separately. Update expectations in a distinct change only for agreed contract changes, new capabilities or a demonstrated coverage gap. Include the input, intended behavior and before/after results.

Packaging runs full regression first. It also requires `tar`, `zip`, `unzip`, and `shasum`. The script writes six archives and `SHA256SUMS` to `dist/` and checks them. Cross-compilation verifies the build. To verify behavior on a target OS, run the tests on that OS.

## Building and checking packages

Run the packaging command in a clean checkout of the chosen commit. Record `git rev-parse HEAD` and `go version` and provide the checksum file from the same build. Projects using the tool should record the version and source and keep a previous executable for rollback.

| OS | Intel or AMD 64-bit | ARM64 |
| --- | --- | --- |
| macOS | `wk-darwin-amd64.tar.gz` | `wk-darwin-arm64.tar.gz` |
| Windows | `wk-windows-amd64.zip` | `wk-windows-arm64.zip` |
| Linux | `wk-linux-amd64.tar.gz` | `wk-linux-arm64.tar.gz` |

With all six archives present, run `shasum -a 256 -c SHA256SUMS` in the package directory on macOS or Linux. For one archive, substitute the actual filename in `shasum -a 256 wk-darwin-arm64.tar.gz` or, in PowerShell, `Get-FileHash .\wk-windows-amd64.zip -Algorithm SHA256`. Compare the result with the matching entry from the same build. Extract the executable and run `wk version`.

The current source is available on `main`. The packaging script creates local files only. It does not sign, notarize, or upload them. The repository has no open-source license at present.

[Regression matrix and independent session observations](acceptance.md)
