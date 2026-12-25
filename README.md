# Workspace Kit

English · [简体中文](README.zh-CN.md)

**Pick up work from the directory you open.** Run `wk` at the workspace root for shared knowledge and domain entry points. Run it inside a task for that card, its revision and the next step. Each session selects its work by location. There is no global current task.

[User guide](docs/usage.md) · [JSON v2](docs/client.md) · [Development and acceptance](docs/development.md)

Try the [minimal workspace](examples/minimal) or follow the [multi-workspace handoff](examples/organization) with independent checkouts and review scopes.

Download a matching archive from [GitHub Releases](https://github.com/desk703/workspace-kit/releases), check SHA256SUMS, extract to a writable directory on PATH and run `wk version`. Check with `wk update --check` and install on request with `wk update`. Source builds report `dev` and skip updates.

## Try the editorial example

Build from the source root with Go 1.25 or newer. On Windows use `go build -o bin/wk.exe ./cmd/wk` and add the binary directory to PATH.

```sh
go build -o bin/wk ./cmd/wk
export PATH="$PWD/bin:$PATH"
wk --root examples/team-en
cd examples/team-en/task/first-review/docs
wk
wk task show --handoff
```

Check the figure in the [draft](examples/team-en/task/first-review/docs/draft.md). Follow the [research guide](examples/team-en/domains/research/AGENTS.md) to find the method and then the source. A session opened in the sibling `welcome` task should see none of that draft’s progress.

## Start a workspace

Run in an empty directory of your choice. This example creates a development task.

```sh
wk workspace init --name Studio
wk task templates
wk task new export --kind dev
cd task/export
wk
wk task update --status active --next "Choose the export format"
wk check
```

The workspace starts with AGENTS.md. Each task has its own AGENTS.md and TASK.md. Agents should create tasks only with explicit human authorization. Keep private evidence and machine settings out of version control. Queries operate locally.

Stable releases start at v1.0.0. Workspaces and JSON retain schemaVersion 2. Test [migration and rollback](docs/usage.md#migration-and-rollback) in a separate directory first.
