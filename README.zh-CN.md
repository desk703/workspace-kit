# Workspace Kit

[English](README.md) · 简体中文

**从工作区进入，从一件事接着做。** 在根目录运行 `wk` 查看共享知识、领域和能力入口。在一项任务或其普通子目录中运行同一命令，定位原卡、当前版本和下一步。无需先选任务，也没有全局的「当前任务」。

[使用指南](docs/usage.zh-CN.md) · [JSON v2](docs/client.zh-CN.md) · [开发与验收](docs/development.zh-CN.md)

从[最小工作区](examples/minimal)看默认入口，或用[多工作区交接练习](examples/organization)验证父子任务、独立副本和跨组授权。

从 [GitHub Releases](https://github.com/desk703/workspace-kit/releases) 下载对应系统与架构的正式包，核对 SHA256SUMS，解压到 PATH 中的可写目录，运行 `wk version`。用 `wk update --check` 查新版，需要时运行 `wk update`。源码构建显示 `dev`，不参与升级。

## 试用

需要 Go 1.25 或更新版本。从源码仓根目录构建，把二进制所在目录加入当前终端的 PATH。Windows 可使用 `go build -o bin/wk.exe ./cmd/wk`。

```sh
go build -o bin/wk ./cmd/wk
export PATH="$PWD/bin:$PATH"
wk --root examples/team
cd examples/team/task/first-review/docs
wk
wk task show --handoff
```

尝试核对[初稿](examples/team/task/first-review/docs/draft.md)里的数字。第一步应看到任务和研究领域的入口，沿[研究指引](examples/team/domains/research/AGENTS.md)找到方法后，再读问卷原文。从同级的 `welcome` 进入时，不应看到待审稿件的进度。

## 新建工作区

在自己选定的空目录中执行。以下示例会创建一项正式开发任务。

```sh
wk workspace init --name Studio --lang zh
wk task templates
wk task new export --kind dev --lang zh
cd task/export
wk
wk task update --status active --next "确定导出格式"
wk check
```

根入口是 AGENTS.md，任务入口是 AGENTS.md 和 TASK.md。人明确要求或授权后才建卡。已有业务约定和上下文由使用者维护。默认仅在本机处理文件，任务目录可包含私有材料。首次提交前检查忽略规则。

正式版从 v1.0.0 开始，工作区和 JSON 协议沿用 schemaVersion 2。旧工作区请先在独立目录验证[迁移与回退](docs/usage.zh-CN.md#迁移与回退)。
