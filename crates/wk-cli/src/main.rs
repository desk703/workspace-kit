//! Workspace Kit command interface.
#![cfg_attr(not(windows), forbid(unsafe_code))]
#![cfg_attr(windows, deny(unsafe_code))]

mod args;
mod check;
mod diagnostic;
mod help;
mod language;
mod spec;
use language::Language;
mod output;
use kit_core::{
    CapabilityKind, Change, Error, Filter, Language as FileLanguage, Revision, Status, TaskArea,
    TaskId, Workspace,
};
mod management;
mod query;
mod todo;
mod update;
use serde_json::json;
use std::{
    env,
    io::{self, Write},
    path::PathBuf,
    process::ExitCode,
};

const VERSION: &str = match option_env!("WK_VERSION") {
    Some(version) => version,
    None => "dev",
};
#[derive(Default, Clone, Copy, PartialEq)]
enum Command {
    #[default]
    View,
    Check,
    CheckList,
    CheckRun,
    Link,
    Unlink,
    RepoAdd,
    RepoRemove,
    RepoList,
    RepoStatus,
    RepoPath,
    Help,
    Spec(&'static spec::Specification),
    Version,
    Upgrade,
    Find,
    List,
    Init,
    Links,
    Show,
    New,
    Update,
    Snapshot,
    Archive,
    Restore,
    TodoNew,
    TodoList,
    TodoShow,
    TodoUpdate,
    TodoPromote,
    TodoRemove,
}

impl Command {
    fn writes(self) -> bool {
        matches!(
            self,
            Self::Link
                | Self::Unlink
                | Self::RepoAdd
                | Self::RepoRemove
                | Self::Init
                | Self::New
                | Self::Update
                | Self::Snapshot
                | Self::Archive
                | Self::Restore
                | Self::TodoNew
                | Self::TodoUpdate
                | Self::TodoPromote
                | Self::TodoRemove
        )
    }
}

#[derive(Default)]
struct Options {
    command: Command,
    lang: Language,
    json: bool,
    json_requested: bool,
    root: Option<String>,
    root_changed: bool,
    empty_root: bool,
    id: Option<String>,
    name: Option<String>,
    status: Option<String>,
    task: Option<String>,
    argument: Option<String>,
    git: bool,
    tree: bool,
    max_depth: Option<usize>,
    check_only: bool,
    major: bool,
    filter: Filter,
    find_kind: Option<CapabilityKind>,
    edits: Change,
    todo: todo::TodoOptions,
    expected: Option<String>,
    dry_run: bool,
    handoff: bool,
    help: bool,
}

/// Preserve the shell's logical working directory when it still identifies
/// this directory. This matters for a relative --root containing "..".
/// The Core owns all normalization and link resolution.
fn explicit_root(root: PathBuf) -> io::Result<PathBuf> {
    if root.is_absolute() {
        return Ok(root);
    }
    let physical = env::current_dir()?;
    #[cfg(unix)]
    if let Some(logical) = env::var_os("PWD").map(PathBuf::from)
        && logical.is_absolute()
        // A PWD such as link/.. can identify the cwd before lexical cleanup
        // and point elsewhere afterwards. Only accept normalized shell paths.
        && !logical.components().any(|c| c == std::path::Component::ParentDir)
        && logical != physical
        && same_file::is_same_file(&logical,&physical).unwrap_or(false)
    {
        return Ok(logical.join(root));
    }
    Ok(physical.join(root))
}

impl Options {
    fn open_existing(&mut self) -> Result<Workspace, Error> {
        match self.root.take() {
            Some(root) => Workspace::open(&explicit_root(root.into())?),
            None => Workspace::discover(&env::current_dir()?),
        }
    }

    // A completed validation can return its report and a failure exit code
    // together. Loading and I/O failures still go through the error channel.
    fn execute(&mut self) -> Result<(String, ExitCode), Error> {
        if self.command == Command::CheckRun && !self.help {
            let ws = self.open_existing()?;
            let args = ws.check_command(self.id.as_deref().ok_or(Error::InvalidId)?)?;
            let (exe, argv) = args.split_first().ok_or(Error::InvalidConfig)?;
            let status = std::process::Command::new(exe)
                .args(argv)
                .current_dir(ws.root())
                .stdin(std::process::Stdio::null())
                .status()?;
            return Ok((
                String::new(),
                ExitCode::from(
                    status
                        .code()
                        .and_then(|v| u8::try_from(v).ok())
                        .unwrap_or(1),
                ),
            ));
        }
        if self.command == Command::Check && !self.help {
            let ws = self.open_existing()?;
            let report = if self.git {
                ws.check_git()?
            } else {
                ws.check()?
            };
            let out = output::Output {
                ws: &ws,
                lang: self.lang,
                json: self.json,
            };
            let code = if report.ok() {
                ExitCode::SUCCESS
            } else {
                ExitCode::FAILURE
            };
            return Ok((out.validation(&report), code));
        }
        self.run().map(|text| (text, ExitCode::SUCCESS))
    }

    fn run(&mut self) -> Result<String, Error> {
        if self.help {
            return Ok(help::render(self.command, self.lang));
        }
        if let Command::Spec(spec) = self.command {
            return Ok(spec.render(self.lang, self.json));
        }
        if self.command == Command::Version {
            return Ok(if self.json {
                format!(
                    "{}\n",
                    json!({"version":VERSION,"schemaVersion":2,"result":VERSION})
                )
            } else {
                format!("{VERSION}\n")
            });
        }
        let lang = self.lang;
        let language = || {
            if lang.chinese() {
                FileLanguage::Chinese
            } else {
                FileLanguage::English
            }
        };
        let explicit = self.root.is_some();
        let mut ws = match self.command {
            Command::Init => Workspace::init(
                &explicit_root(self.root.take().map(PathBuf::from).unwrap_or_default())?,
                self.id.as_deref(),
                self.name.as_deref(),
                language(),
            )?,
            _ => self.open_existing()?,
        };
        if self.command.management() {
            return self.manage(&mut ws, explicit);
        }
        let out = output::Output {
            ws: &ws,
            lang: self.lang,
            json: self.json,
        };
        match self.command {
            Command::Init => {
                return ws
                    .view()
                    .and_then(|view| out.start(view))
                    .map_err(|e| Error::Initialized(Box::new(e)));
            }
            Command::View => return out.start(ws.view()?),
            Command::Links if self.tree => {
                return Ok(out.tree(&ws.tree(self.max_depth.unwrap_or(3))?));
            }
            command if command.todo() => return self.todo(&out, language()),
            Command::Find => {
                return Ok(
                    out.find(ws.find(self.find_kind, self.filter.query.as_deref().unwrap_or(""))?)
                );
            }
            Command::List => {
                let mut filter = std::mem::take(&mut self.filter);
                filter.status = self.status.as_deref().map(Status::parse).transpose()?;
                return Ok(out.inventory(ws.inventory(&filter)?));
            }
            Command::Links => return Ok(out.links(ws.linked()?)),
            _ => (),
        }
        let id = match self.id.as_deref() {
            Some("") | None => {
                let resolved = ws.current_task()?;
                self.id = Some(resolved.as_str().into());
                resolved
            }
            Some(s) => TaskId::new(s)?,
        };
        let editor = ws.task_editor();
        let detail = match self.command {
            Command::New => {
                return Ok(out.task(editor.create(
                    &id,
                    self.filter.kind.as_deref().unwrap_or("general"),
                    language(),
                    &self.edits,
                )?));
            }
            Command::Archive => return Ok(out.task(editor.archive(&id)?)),
            Command::Restore => return Ok(out.task(editor.restore(&id)?)),
            Command::Snapshot => {
                let expected = self.expected.as_deref().map(Revision::parse).transpose()?;
                return Ok(out.snapshot(editor.snapshot(&id, expected.as_ref(), self.dry_run)?));
            }
            Command::Update => {
                let edits = Change {
                    status: self.status.as_deref().map(Status::parse).transpose()?,
                    ..std::mem::take(&mut self.edits)
                };
                let expected = self.expected.as_deref().map(Revision::parse).transpose()?;
                if self.dry_run {
                    editor.preview(&id, &edits, expected.as_ref())?
                } else {
                    editor.update(&id, &edits, expected.as_ref())?
                }
            }
            _ => ws.read_task(&id, self.filter.area)?,
        };
        out.detail(detail, self.handoff)
    }
}

fn main() -> ExitCode {
    let mut opts = Options::default();
    let Ok(args) = env::args_os()
        .skip(1)
        .map(|s| s.into_string())
        .collect::<Result<Vec<_>, _>>()
    else {
        eprintln!("wk: arguments must be UTF-8");
        return ExitCode::from(2);
    };
    if let Err(message) = opts.parse(args) {
        eprintln!("{message}");
        return ExitCode::from(2);
    }
    let lang = opts.lang;
    if opts.command == Command::Upgrade && !opts.help {
        let result = update::execute(&opts).and_then(|(out, committed)| {
            deliver(io::stdout().lock(), &out, false, lang).map_err(|err| {
                if committed {
                    format!(
                        "{} {err}",
                        lang.text(
                            "Program updated. Check wk version before retrying.",
                            "程序已升级，请先用 wk version 核对版本。"
                        )
                    )
                } else {
                    err
                }
            })
        });
        return match result {
            Ok(()) => ExitCode::SUCCESS,
            Err(e) => {
                let _ = writeln!(io::stderr().lock(), "wk: {e}");
                ExitCode::FAILURE
            }
        };
    }
    let writes = opts.command.writes() && !opts.help && !opts.dry_run;
    let (result, exit) = match opts.execute() {
        Ok(output) => output,
        Err(error) => {
            let _ = writeln!(io::stderr().lock(), "wk: {}", opts.diagnostic(&error));
            return ExitCode::FAILURE;
        }
    };
    // Only a successful operation can have committed here. A failed
    // notification must never dispatch the command a second time.
    let initialized = writes && opts.command == Command::Init;
    let registered = writes && opts.command.management();
    match deliver(
        io::stdout().lock(),
        &result,
        writes && !initialized && !registered && !opts.command.todo(),
        lang,
    ) {
        Ok(()) => exit,
        Err(message) => {
            let context = if registered {
                lang.text(
                    "Registration committed. Read the workspace again before retrying. ",
                    "登记已写入，请先重新读取工作区再决定是否重试。",
                )
            } else if writes && opts.command.todo() {
                lang.text(
                    "Check the local Todo and any new task before retrying. ",
                    "重试前请核对本机待办和新建的任务。",
                )
            } else if initialized {
                lang.text(
                    "Workspace initialized. Reopen the workspace before deciding whether to retry. ",
                    "工作区已初始化，请重新读取工作区后再决定是否重试。",
                )
            } else {
                ""
            };
            let _ = writeln!(io::stderr().lock(), "wk: {context}{message}");
            ExitCode::FAILURE
        }
    }
}

fn deliver(
    mut stdout: impl Write,
    output: &str,
    committed: bool,
    lang: Language,
) -> Result<(), String> {
    stdout.write_all(output.as_bytes()).and_then(|()| stdout.flush()).map_err(|error| {
        let context = if committed {
            lang.text(
                "Change committed. Output delivery failed. Please read the task again before deciding whether to retry",
                "已写入，结果未送达。请重新读取任务后再决定是否重试",
            )
        } else {
            lang.text("Output delivery failed", "结果未送达")
        };
        format!("{context} ({error})")
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(args: &[&str]) -> Result<Options, String> {
        let mut opts = Options::default();
        opts.parse(args.iter().map(|s| s.to_string()).collect())?;
        Ok(opts)
    }

    #[test]
    fn optional_revision_and_explicit_empty_revision_are_distinct() {
        let opts = parse(&[
            "--lang",
            "en",
            "task",
            "update",
            "--owner",
            "Ada",
            "--dry-run",
        ])
        .unwrap();
        assert!(opts.dry_run);
        assert!(opts.expected.is_none());
        assert!(parse(&["task", "update", "--owner", "Ada", "--if-match", ""]).is_err());
        assert!(parse(&["task", "update", "--owner", "Ada", "--if-match="]).is_err());
        assert!(parse(&["--root", "", "task", "show"]).is_err());
    }

    #[test]
    fn option_like_text_is_a_literal_value_and_unsupported_edits_are_rejected() {
        assert!(
            parse(&[
                "--json",
                "task",
                "update",
                "example",
                "--next",
                "--help",
                "--owner=",
                "--lang=zh"
            ])
            .is_err()
        );
        let opts = parse(&[
            "--json",
            "task",
            "update",
            "example",
            "--next=--help",
            "--owner=",
            "--lang=zh",
        ])
        .unwrap();
        assert_eq!(opts.id.as_deref(), Some("example"));
        assert_eq!(opts.edits.next.as_deref(), Some("--help"));
        assert_eq!(opts.edits.owner.as_deref(), Some(""));
        assert!(!opts.help && opts.json && opts.lang.chinese());
        assert!(parse(&["task", "show", "--owner", "Ada"]).is_err());
        let domain = parse(&["task", "update", "--domain", "other"]).unwrap();
        assert_eq!(domain.edits.domain.as_deref(), Some("other"));
        assert!(parse(&["task", "update", "--kind", "other"]).is_err());
        assert!(parse(&["task", "update", "--authorization", "Publish"]).is_err());
    }
    #[test]
    fn late_flush_failure_records_the_commit_state_without_replaying_output() {
        #[derive(Default)]
        struct FailFlush(Vec<u8>);
        impl Write for FailFlush {
            fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
                self.0.extend_from_slice(bytes);
                Ok(bytes.len())
            }
            fn flush(&mut self) -> io::Result<()> {
                Err(io::Error::other("flush error"))
            }
        }
        for committed in [true, false] {
            let mut output = FailFlush::default();
            let message = deliver(
                &mut output,
                "private content",
                committed,
                Language::default(),
            )
            .unwrap_err();
            assert_eq!(output.0, b"private content");
            assert!(message.contains("flush error") && !message.contains("private"));
            assert_eq!(message.contains("committed"), committed);
        }
    }
}
