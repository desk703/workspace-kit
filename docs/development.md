# Development and verification

[简体中文](development.zh-CN.md) · [User guide](usage.md) · [Workspace conventions](workspace.md) · [JSON v2](client.md)

Use Rust 1.89 or newer with Cargo, rustfmt, Clippy and Git at the source root. You can start without an installed wk. Link tests on Windows need permission to create symbolic links.

```sh
cargo build --release --locked -p wk-cli
```

## Where to make changes

Review the [design decisions](design.md) before changing objects, commands or discovery. Keep runnable procedures in the user guide, checks in the [specification](workspace.md) and program interfaces in [JSON v2](client.md). When a check changes, update both languages of the specification first, then the implementation, examples and regression tests.

- [kit-core](../crates/kit-core/src/lib.rs) provides workspaces, tasks, repositories and typed errors. Rust applications can depend on it directly. The [consumer test](../crates/wk-cli/tests/consumer.rs) compares library results, real files and CLI JSON v2.
- [wk-cli](../crates/wk-cli/src/main.rs) parses commands, selects the language and renders output and exit codes. English is the default. `--lang` overrides `WK_LANG` and works before the command or among its options. Only `auto` checks LC_ALL, LC_MESSAGES and LANG in order. When all are empty, macOS reads the first user preference with a one-second timeout and Windows uses the UI language. Unknown languages select English.
- [wk-release](../crates/wk-release/src/lib.rs) shares version, naming and archive rules between upgrades and packaging. [xtask](../crates/xtask) handles reports, comparisons and packages.

## Maintaining type specifications

Locate the module in the [architecture](architecture.md). Maintain one bilingual authoring source in `crates/kit-core/src/<type>/spec.md` and the adjacent spec.zh-CN.md. The CLI embeds these at compile time. Startup lists commands only.

1. Use a first-line heading for the JSON title. Explain how responsibilities differ from related objects.
2. In “Checks”, summarize the relevant specification and distinguish errors, warnings and unchecked behavior.
3. In “Recommendations”, give a minimal approach, conditions and pitfalls. Separate preparation and use of external tools, including the permissions for each.
4. In “Example”, use the editorial studio. Specify the relative path and prerequisites. Include one copyable fictional file or header excerpt in a `markdown` fence, without credentials.
5. In “Verify”, give read-only checks, expected results, judgment calls and the authorization needed for any actions.

When changing an entry update the [command definitions](../crates/wk-cli/src/spec.rs), [user guide links](usage.md#type-specifications) and [regression cases](../crates/wk-cli/tests/queries/spec.rs). Cases should cover sections, commands, text and JSON in both languages, offline use and errors. For changes to startup or handoff code, assess affected scenarios under the [verification policy](#how-to-verify).

## Reading and writing

`Workspace::open` accepts an absolute workspace root. `Workspace::discover` walks up from an absolute starting path, stopping at an invalid marker or Git boundary. Both collapse `.` and `..` before resolving remaining links. The CLI resolves a relative `--root` from the current directory. It uses Unix PWD only when it names the same physical directory and contains no `..`.

[Clients](client.md#rust-clients) keep the physical root, workspace ID, task ID and card revision together. Each operation rechecks directory identities and settings. Two copies with identical IDs and card contents remain independent write targets.

- `Workspace::init` selects an existing directory without searching parents. It preserves local material, guides and ignore files, validates local settings and publishes the shared marker last. Initializers share `.wk-write.lock`. On failure, cleanup checks the identity of each new entry and preserves material adopted by a successful initializer.
- Inside a task, `wk` reads only that card. `wk find` searches visible entries and reads at most 4096 bytes per Domain or Tool entry and parses Skill YAML headers on demand (1 MiB bound). Startup reads up to six selected descriptions. `task list` combines filters and reports counts before filtering. Check the authorization summary from `task show --handoff` against the original.
- `workspace.task_editor()` provides `create`, `preview`, `update`, `snapshot`, `archive` and `restore`. `Workspace::preview` and `update` use the same checks. Optional `Change` fields distinguish omission from clearing. Previews take no locks. Submit the original revision and reread after committing. Restore archived cards before editing them.
- Creation checks both task areas, the classification, references and parents. It rechecks name collisions in private staging on the destination volume. Only the card and handoff instructions are written. Whole-directory moves stop at links, checkouts, Git metadata, nested workspaces or protected entries. Cross-volume moves fail without copying and deleting.
- Match exclusions against requested and actual names at every level. Linux needs access to its own `/proc/self/fd` when exclusions apply. Windows rejects reparse points and uses `MoveFileExW` with overwrite and cross-volume copying disabled.
- `workspace link/unlink` and `repo add/remove` edit the shared configuration only. Check local mappings, active tasks and archives before removal. `repo path` honors task-specific copies. The explicit `task snapshot`, `repo status` and `check --git` commands use local Git.
- `wk check` validates structure and declarations offline under the [workspace rules](workspace.md). It verifies material links without reading attachment contents. Warnings exit 0. Errors still produce a report and exit 1. `check list` lists descriptions only. After reviewing the command, use `check run NAME` to run it in the workspace root with its exact arguments, output and exit status.

In a write request, `--owner --dry-run` lacks a value. Use `--owner=--dry-run` or `--next=--lang=zh` for literals. Conflicting roots or revisions and cancelling an earlier preview or help request exit 2 before opening the workspace. A single `--dry-run=false` commits. After lock conflicts, cleanup failures, interruptions or failed output after a commit, inspect the original, both directories and lock ownership before retrying.

## How to verify

For documentation-only changes, review the diff, links, examples and consistency across languages. Skip regression runs, independent agent sessions and A/B evaluations. No approval request is needed.

Consider regression only for changes to code that affects agent behavior, such as startup, discovery, guide loading, authorization or task handoff. Explain the risk and proposed commands or cases. **Wait for the user to explicitly approve this run and its scope.** Requests to develop, commit or update a pull request do not authorize regression. Without approval, skip the run and proceed with delivery.

Select commands as needed. Program regression, independent agent acceptance and A/B evaluations each need explicit approval. The same rule applies to commands that trigger regression indirectly.

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo xtask verify --regression
```

In this repository `wk check run verify` calls `cargo xtask verify` to check formatting, run Clippy and execute `cargo test`. `--regression` builds an optimized local binary for CLI tests. Compare trusted executables with `cargo xtask verify --candidate /path/to/wk --compare /path/to/reference`. Only public CLI tests run against the reference. Library and internal tests describe the current source. On supported ThreadSanitizer hosts use `cargo +nightly xtask verify --race` with rust-src installed.

Check the exit code and `tests/.runs/latest.json`, replaced on each run. Review the suite digest, supplied candidate SHA-256, failures, skips, observations and changes. Tests cover seven examples, competing processes, Git worktrees, isolated clones and handoffs between workspaces. Use fictional temporary copies for writes and offline fixtures for upgrades. Update the bilingual rules first when changing behavior. For approved comparisons, retain the input, rationale and results for both versions.

When the user approves [independent acceptance cases](../tests/agent-cases.md), start a fresh session per selected case without development history. Supply only the environment and user request. The main agent reviews actual reads, file changes and conclusions and reports case IDs, results and unverified items.

### Targeted handoff acceptance

When authorized for handoff only, run `cargo test --locked -p wk-cli --test queries -- 'checkouts::handoff::'`. These [cases](../crates/wk-cli/tests/queries/handoff.rs) use Git in temporary example copies with two workspace clones and two code repositories. Verify read-only previews, first baselines, checkout selection, preservation on dirty or missing copies, comparisons, archive/restore and local isolation. Also cover malformed files, lock conflicts and path protection. No live remote is contacted. For agent interpretation, see [PD-09](../tests/agent-cases.md).

## Packaging and releases

Packaging triggers regression and requires [prior approval](#how-to-verify). `sh scripts/build.sh` or `cargo xtask package` verifies the candidate and creates six archives and `SHA256SUMS` in `dist/dev/`. Each archive contains only `wk` or `wk.exe`. Local full packaging needs the Rust targets, linkers and SDKs for macOS, Linux and Windows on amd64 and arm64. Non-Windows hosts use GNU and gnullvm to cross-build Windows archives. Cross-built packages still need testing on their target systems.

Releases require separate authorization. Verify the commit on main before pushing only a new stable `vX.Y.Z` tag. The [release workflow](../.github/workflows/release.yml) checks tag and ancestry, runs `cargo xtask package` per platform and verifies names, contents, architectures and checksums. It publishes the matching draft after uploading all six archives and the manifest. Inspect the draft after a failure and leave existing releases intact.
