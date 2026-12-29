//! Parse two flag sets around a single command and its optional positional
//! argument. Neither a terminator nor a missing subcommand can restart dispatch.
use super::{CapabilityKind, Command, Language, Options, TaskArea};
use std::{env, iter::Peekable, vec::IntoIter};

type Arguments = Peekable<IntoIter<String>>;

fn positional(args: &mut Arguments) -> Option<String> {
    args.next_if(|arg| !arg.starts_with('-'))
}

// Reserve option-shaped tokens even if the option is unknown in this command.
// A misspelt guard must never become an edit. Text containing spaces, negative
// numbers and a lone hyphen remain ordinary values.
fn option_token(token: &str) -> bool {
    let token = token.trim();
    if token == "--" {
        return true;
    }
    let Some(rest) = token.strip_prefix("--").or_else(|| token.strip_prefix('-')) else {
        return false;
    };
    let name = rest.split_once('=').map_or(rest, |(name, _)| name);
    name.as_bytes().first().is_some_and(u8::is_ascii_alphabetic)
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
}

fn replace_constraint(slot: &mut Option<String>, value: String) -> bool {
    let changed = slot
        .as_ref()
        .is_some_and(|old| !old.is_empty() && *old != value);
    *slot = Some(value);
    changed
}

fn enable_guard(slot: &mut bool, enabled: bool, name: &str, lang: Language) -> Result<(), String> {
    if *slot && !enabled {
        return Err(if lang.chinese() {
            format!("不能在同一命令中取消已启用的 {name}，请单独确认后再执行")
        } else {
            format!("cannot disable {name} in the same command. Confirm the action separately")
        });
    }
    *slot = enabled;
    Ok(())
}

impl Options {
    fn check_root(&self) -> Result<(), String> {
        if self.root.as_deref() == Some("")
            || (matches!(
                self.command,
                Command::Init
                    | Command::CheckRun
                    | Command::Link
                    | Command::Unlink
                    | Command::RepoAdd
                    | Command::RepoRemove
            ) && self.empty_root)
        {
            return Err(self
                .lang
                .text("--root cannot be empty", "--root 不能为空")
                .into());
        }
        Ok(())
    }

    pub(super) fn parse(&mut self, args: Vec<String>) -> Result<(), String> {
        self.lang = env::var("WK_LANG")
            .ok()
            .as_deref()
            .and_then(Language::parse)
            .unwrap_or_default();
        let mut args = args.into_iter().peekable();
        self.flags(&mut args)?;
        self.check_root()?;
        if self.help {
            return Ok(());
        }

        self.select(&mut args)?;
        self.flags(&mut args)?;
        if self.root_changed && (self.command.writes() || self.command == Command::CheckRun) {
            return Err(self
                .lang
                .text(
                    "conflicting --root values. Specify one workspace for a write",
                    "--root 的值冲突，写入时请只指定一个工作区",
                )
                .into());
        }
        if self.command == Command::Help {
            self.help = true;
        }
        if self.help {
            return Ok(());
        }
        self.check_root()?;
        self.validate()?;
        if let Some(arg) = args.next() {
            return Err(format!(
                "{} {arg}",
                self.lang.text("unexpected argument", "多余参数")
            ));
        }
        Ok(())
    }

    fn select(&mut self, args: &mut Arguments) -> Result<(), String> {
        self.command = match positional(args).as_deref() {
            None | Some("") => Command::View,
            Some("help") => Command::Help,
            Some("version") => Command::Version,
            Some("update") => Command::Upgrade,
            Some("check") => match positional(args).as_deref() {
                None | Some("") => Command::Check,
                Some("list") => Command::CheckList,
                Some("run") => Command::CheckRun,
                Some(sub) => {
                    return Err(format!(
                        "{} check {sub}",
                        self.lang.text("unsupported command", "不支持的命令")
                    ));
                }
            },
            Some("find") => {
                self.filter.query = positional(args);
                Command::Find
            }
            Some(word) => {
                let Some(spec) = super::spec::TYPES.iter().find(|t| t.id == word) else {
                    return Err(format!(
                        "{} {word}",
                        self.lang.text("unsupported command", "不支持的命令")
                    ));
                };
                let group = spec.id;
                match (group, positional(args).as_deref()) {
                    (_, None) => Command::Spec(spec),
                    ("repo", Some("add")) => Command::RepoAdd,
                    ("repo", Some("remove")) => Command::RepoRemove,
                    ("repo", Some("list")) => Command::RepoList,
                    ("repo", Some("path")) => Command::RepoPath,
                    ("repo", Some("status")) => Command::RepoStatus,
                    ("workspace", Some("link")) => Command::Link,
                    ("workspace", Some("unlink")) => Command::Unlink,
                    ("workspace", Some("init")) => Command::Init,
                    ("workspace", Some("list")) => Command::Links,
                    ("workspace", Some("route")) => {
                        self.filter.query = positional(args);
                        Command::Route
                    }
                    ("todo", Some("new")) => Command::TodoNew,
                    ("todo", Some("list")) => Command::TodoList,
                    ("todo", Some("show")) => Command::TodoShow,
                    ("todo", Some("publish")) => Command::TodoPublish,
                    ("todo", Some("claim")) => Command::TodoClaim,
                    ("todo", Some("promote")) => Command::TodoPromote,
                    ("todo", Some("release")) => Command::TodoRelease,
                    ("todo", Some("dismiss")) => Command::TodoDismiss,
                    ("todo", Some("sync")) => Command::TodoSync,
                    ("task", Some("list")) => Command::List,
                    ("task", Some("show")) => Command::Show,
                    ("task", Some("new")) => Command::New,
                    ("task", Some("update")) => Command::Update,
                    ("task", Some("archive")) => Command::Archive,
                    ("task", Some("restore")) => Command::Restore,
                    (_, Some(sub)) => {
                        return Err(format!(
                            "{} {group} {sub}",
                            self.lang.text("unsupported command", "不支持的命令")
                        ));
                    }
                }
            }
        };
        if matches!(
            self.command,
            Command::Link
                | Command::Unlink
                | Command::RepoAdd
                | Command::RepoRemove
                | Command::RepoPath
                | Command::RepoStatus
                | Command::CheckRun
                | Command::Show
                | Command::New
                | Command::Update
                | Command::Archive
                | Command::Restore
                | Command::TodoShow
                | Command::TodoClaim
                | Command::TodoPublish
                | Command::TodoRelease
                | Command::TodoDismiss
                | Command::TodoPromote
        ) {
            self.id = positional(args);
            if matches!(self.command, Command::Link | Command::RepoAdd) {
                self.argument = positional(args);
            }
        }
        Ok(())
    }

    fn flags(&mut self, args: &mut Arguments) -> Result<(), String> {
        while let Some(arg) = args.next_if(|s| s.starts_with('-') && s != "-") {
            if arg == "--" {
                break;
            }
            let l = self.lang;
            let (name, inline) = match arg.split_once('=') {
                Some((k, v)) => (k, Some(v)),
                None => (arg.as_str(), None),
            };
            let normalized;
            let name = if !name.starts_with("--") {
                normalized = format!("-{name}");
                normalized.as_str()
            } else {
                name
            };
            let lang_usage = || l.text("use --lang auto, en or zh", "请使用 --lang auto、en 或 zh");
            let mut value = || {
                if let Some(value) = inline {
                    return Ok(value.to_owned());
                }
                // Read-only filters do not turn a search term into an edit.
                let guarded = self.command.writes() || matches!(name, "--root" | "--lang");
                if let Some(value) = args.next_if(|next| !guarded || !option_token(next)) {
                    return Ok(value);
                }
                if name == "--lang" && args.peek().is_none() {
                    return Err(lang_usage().to_owned());
                }
                Err(if l.chinese() {
                    format!("{name} 缺少值。若值是选项文本，请使用 {name}=值")
                } else {
                    format!("{name} needs a value. For literal option text use {name}=VALUE")
                })
            };
            let boolean = || match inline {
                None | Some("true") => Ok(true),
                Some("false") => Ok(false),
                Some("1" | "t" | "T" | "True" | "TRUE") => Ok(true),
                Some("0" | "f" | "F" | "False" | "FALSE") => Ok(false),
                Some(bad) if l.chinese() => Err(format!(
                    "{name} 的布尔值 {bad:?} 无效，请使用 true 或 false"
                )),
                Some(bad) => Err(format!(
                    "invalid boolean value {bad:?} for {}: parse error",
                    &name[1..]
                )),
            };
            let metadata = matches!(self.command, Command::New | Command::Update);
            match name {
                "--lang" => self.lang = Language::parse(&value()?).ok_or_else(lang_usage)?,
                "--json" => {
                    self.json = boolean()?;
                    self.json_requested |= self.json;
                }
                "--check" if self.command == Command::Upgrade => {
                    if !boolean()? {
                        return Err(l
                            .text("--check cannot be disabled", "不能关闭 --check")
                            .into());
                    }
                    self.check_only = true;
                }
                "--major" if self.command == Command::Upgrade => self.major = boolean()?,
                "--git" if self.command == Command::Check => self.git = boolean()?,
                "--repo" if self.command == Command::Route => self.todo.repo = Some(value()?),
                "--max-depth" if self.command == Command::Route => {
                    self.todo.depth = Some(
                        value()?
                            .parse::<usize>()
                            .ok()
                            .filter(|n| *n <= 8)
                            .ok_or("--max-depth 0..8")?,
                    )
                }
                "--target" if self.command == Command::TodoNew => {
                    if replace_constraint(&mut self.todo.target, value()?) {
                        return Err("conflicting --target".into());
                    }
                }
                "--title" if self.command == Command::TodoNew => self.todo.title = Some(value()?),
                "--expect" if self.command == Command::TodoNew => self.todo.expect = value()?,
                "--reason" if self.command == Command::TodoDismiss => {
                    self.todo.reason = Some(value()?)
                }
                "--result" if self.command == Command::TodoSync => {
                    self.todo.result = Some(value()?)
                }
                "--evidence" if self.command == Command::TodoSync => {
                    self.todo.evidence = Some(value()?)
                }
                "--pull" if self.command == Command::TodoSync => {
                    enable_guard(&mut self.todo.pull, boolean()?, name, l)?
                }
                "--push" if self.command == Command::TodoSync => {
                    if replace_constraint(&mut self.id, value()?) {
                        return Err("conflicting --push".into());
                    }
                }
                "--task" if self.command.checkout() || self.command == Command::TodoPromote => {
                    let v = value()?;
                    if v.is_empty() {
                        return Err(l.text("--task cannot be empty", "--task 不能为空").into());
                    }
                    if replace_constraint(&mut self.task, v) {
                        return Err(l
                            .text("conflicting --task values", "--task 的值冲突")
                            .into());
                    }
                }
                "--help" | "--h" => enable_guard(&mut self.help, boolean()?, "--help", l)?,
                "--root" => {
                    let root = value()?;
                    self.empty_root |= root.is_empty();
                    self.root_changed |= replace_constraint(&mut self.root, root);
                }
                "--id" if self.command == Command::Init => {
                    let id = value()?;
                    if id.is_empty() {
                        return Err(l.text("--id cannot be empty", "--id 不能为空").into());
                    }
                    if replace_constraint(&mut self.id, id) {
                        return Err(l
                            .text(
                                "conflicting --id values. Specify one workspace ID",
                                "--id 的值冲突，请只指定一个工作区 ID",
                            )
                            .into());
                    }
                }
                "--name" if self.command == Command::Init => self.name = Some(value()?),
                "--handoff" if self.command == Command::Show => self.handoff = boolean()?,
                "--archived" if matches!(self.command, Command::Show | Command::List) => {
                    self.filter.area = if boolean()? {
                        TaskArea::Archive
                    } else {
                        TaskArea::Active
                    };
                }
                "--kind"
                    if matches!(self.command, Command::List | Command::Find | Command::New) =>
                {
                    self.filter.kind = Some(value()?)
                }
                "--parent" if self.command == Command::List => self.filter.parent = Some(value()?),
                "--query" if self.command == Command::List => self.filter.query = Some(value()?),
                "--domain" if self.command == Command::List => self.filter.domain = Some(value()?),
                "--status" if self.command == Command::List => self.status = Some(value()?),
                "--status" if self.command == Command::TodoList => self.status = Some(value()?),
                "--dry-run" if matches!(self.command, Command::Update | Command::TodoPublish) => {
                    enable_guard(&mut self.dry_run, boolean()?, "--dry-run", l)?
                }
                "--status" if self.command == Command::Update => self.status = Some(value()?),
                "--owner" if metadata || self.command == Command::TodoClaim => {
                    self.edits.owner = Some(value()?)
                }
                "--parent" if metadata => self.edits.parent = Some(value()?),
                "--domain" if metadata => self.edits.domain = Some(value()?),
                "--related" if metadata => self.edits.related = Some(value()?),
                "--repos" if metadata || self.command == Command::TodoNew => {
                    self.edits.repositories = Some(value()?)
                }
                "--task-copies" if metadata => self.edits.task_copies = Some(value()?),
                "--next" if self.command == Command::Update => self.edits.next = Some(value()?),
                "--if-match" if self.command == Command::Update || self.command.todo_guarded() => {
                    if replace_constraint(&mut self.expected, value()?) {
                        return Err(l
                            .text(
                                "conflicting --if-match values. Keep the original revision",
                                "--if-match 的值冲突，请保留原始修订",
                            )
                            .into());
                    }
                }
                _ if l.chinese() => return Err(format!("未知选项 {name}")),
                _ => return Err(format!("flag provided but not defined: {}", &name[1..])),
            }
        }
        Ok(())
    }

    fn validate(&mut self) -> Result<(), String> {
        if self.expected.as_deref() == Some("") {
            return Err(self
                .lang
                .text("--if-match cannot be empty", "--if-match 不能为空")
                .into());
        }
        if matches!(self.command, Command::List | Command::Find | Command::New) {
            for (name, value) in [
                ("kind", &self.filter.kind),
                ("parent", &self.filter.parent),
                ("query", &self.filter.query),
                ("domain", &self.filter.domain),
                ("status", &self.status),
            ] {
                if value.as_deref() == Some("") && (self.command == Command::List || name == "kind")
                {
                    return Err(format!(
                        "--{name} {}",
                        self.lang.text("cannot be empty", "不能为空")
                    ));
                }
            }
        }
        if self.command == Command::Find {
            self.find_kind = match self.filter.kind.as_deref() {
                None => None,
                Some("domain") => Some(CapabilityKind::Domain),
                Some("skill") => Some(CapabilityKind::Skill),
                Some("tool") => Some(CapabilityKind::Tool),
                _ => {
                    return Err(self
                        .lang
                        .text(
                            "--kind must be domain, skill or tool",
                            "--kind 只接受 domain、skill 或 tool",
                        )
                        .into());
                }
            };
        }
        if self.command.todo() {
            return self.validate_todo();
        }
        if self.command == Command::Upgrade
            && (self.root.is_some()
                || (self.check_only && self.major)
                || (!self.check_only && self.json_requested))
        {
            return Err("wk update [--check [--json] | --major]".into());
        }
        if self.command == Command::CheckRun && self.json_requested {
            return Err(self
                .lang
                .text(
                    "check run does not support --json",
                    "check run 不支持 --json",
                )
                .into());
        }
        if self.id.as_deref().is_none_or(str::is_empty)
            || (matches!(self.command, Command::Link | Command::RepoAdd)
                && self.argument.as_deref().is_none_or(str::is_empty))
        {
            let command = match self.command {
                Command::Show if self.filter.area == TaskArea::Archive => "task show",
                Command::Archive => "task archive",
                Command::Restore => "task restore",
                Command::New => "task new",
                Command::CheckRun => "check run",
                Command::RepoPath => "repo path",
                Command::RepoAdd => "repo add",
                Command::RepoRemove => "repo remove",
                Command::Link => "workspace link",
                Command::Unlink => "workspace unlink",
                _ => return Ok(()),
            };
            return Err(format!(
                "{command} {}",
                self.lang.text(
                    "requires an ID or name and any required target",
                    "需要指定 ID 或名称及相应目标",
                )
            ));
        }
        Ok(())
    }
}
