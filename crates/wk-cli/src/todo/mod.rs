//! Todo CLI. Only explicit publication, handling and synchronization open Git.
mod git;
use crate::{Command, Command::*, Options, output::Output};
use kit_core::{
    Error, Language, Revision, TaskId, Workspace,
    todo::{Action, TodoError, TodoStatus, TodoView},
};
use serde_json::json;
use std::{
    fmt::Write,
    time::{SystemTime, UNIX_EPOCH},
};

#[derive(Default)]
pub(super) struct TodoOptions {
    pub target: Option<String>,
    pub title: Option<String>,
    pub expect: String,
    pub repo: Option<String>,
    pub depth: Option<usize>,
    pub pull: bool,
    pub result: Option<String>,
    pub evidence: Option<String>,
    pub reason: Option<String>,
}
impl Command {
    pub(super) fn todo_guarded(self) -> bool {
        matches!(
            self,
            TodoPublish | TodoClaim | TodoRelease | TodoDismiss | TodoPromote
        )
    }
    pub(super) fn todo(self) -> bool {
        self.todo_guarded() || matches!(self, TodoList | TodoShow | TodoNew | TodoSync)
    }
}

impl Options {
    pub(super) fn validate_todo(&self) -> Result<(), String> {
        let missing = |v: &Option<String>| v.as_deref().is_none_or(|s| s.trim().is_empty());
        let invalid = match self.command {
            TodoSync => {
                self.todo.pull == self.id.is_some()
                    || self.id.as_deref() == Some("")
                    || self.todo.pull
                        && (self.todo.result.is_some() || self.todo.evidence.is_some())
            }
            TodoNew => missing(&self.todo.title),
            TodoList => self.status.as_deref().is_some_and(|s| {
                !matches!(s, "open" | "claimed" | "linked" | "done" | "dismissed")
            }),
            TodoShow => missing(&self.id),
            op => {
                missing(&self.id)
                    || (!self.dry_run && missing(&self.expected))
                    || op == TodoPromote && missing(&self.task)
                    || op == TodoDismiss && missing(&self.todo.reason)
            }
        };
        if invalid {
            return Err(self.lang.text("Invalid Todo arguments. Check required ID, options and --if-match with wk todo --help.","待办参数有误，请用 wk todo --help 核对 ID、必填选项和 --if-match。").into());
        }
        Ok(())
    }

    fn sync_age(&self, time: u64) -> String {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs();
        let Some(seconds) = now.checked_sub(time) else {
            return self
                .lang
                .text("check system clock", "请核对系统时间")
                .into();
        };
        let (count, en, zh) = match seconds {
            0..60 => (seconds, "s", "秒"),
            60..3600 => (seconds / 60, "m", "分钟"),
            3600..86400 => (seconds / 3600, "h", "小时"),
            _ => (seconds / 86400, "d", "天"),
        };
        if self.lang.chinese() {
            format!("{count} {zh}前同步")
        } else {
            format!("synced {count}{en} ago")
        }
    }

    pub(super) fn route(&self, out: &Output) -> Result<String, Error> {
        let store = git::endpoint().ok().map(|s| Workspace::todo_store_id(&s));
        let routes = out.ws.routes(
            self.filter.query.as_deref().unwrap_or(""),
            self.todo.repo.as_deref(),
            self.todo.depth.unwrap_or(3),
            store.as_deref(),
        )?;
        if self.json {
            return Ok(out.send(json!(routes)));
        }
        let mut text = String::new();
        if let Some(at) = routes.catalog_synced_at {
            writeln!(
                text,
                "{} · {}",
                self.lang.text("Catalog", "共享目录"),
                self.sync_age(at)
            )
            .unwrap();
        }
        for row in routes.candidates {
            let location = row
                .root
                .map(|p| p.display().to_string())
                .unwrap_or_else(|| self.lang.text("catalog", "共享目录").into());
            writeln!(
                text,
                "{} [{}] {} · {} · {} · {}",
                row.workspace_id,
                row.score,
                row.via.join(" → "),
                row.reasons.join(", "),
                row.description,
                location
            )
            .unwrap();
        }
        for warning in routes.warnings {
            writeln!(text, "! {warning}").unwrap();
        }
        writeln!(
            text,
            "{} {}",
            self.lang.text("Recommended", "建议归属"),
            routes
                .recommended
                .as_deref()
                .unwrap_or_else(|| self.lang.text("Review candidates", "请核对候选"))
        )
        .unwrap();
        Ok(text)
    }

    fn rows(&self, out: &Output, items: &[TodoView]) -> String {
        if self.json {
            return out.send(json!(items));
        }
        if items.is_empty() {
            return self.lang.text("No Todos\n", "暂无待办\n").into();
        }
        let mut text = String::new();
        for v in items {
            let m = &v.todo.meta;
            let mut state = v.sync_state.to_owned();
            if v.held_here {
                state.push_str(self.lang.text(" · held here", " · 本机认领"));
            }
            if let Some(at) = v.last_synced_at {
                write!(state, " · {}", self.sync_age(at)).unwrap();
            }
            writeln!(
                text,
                "[{} · {}] {} → {}  {}  {}",
                json!(m.status).as_str().unwrap(),
                state,
                m.id,
                m.workspace_id,
                v.todo.title,
                v.revision.as_str()
            )
            .unwrap();
        }
        text
    }

    pub(super) fn todo(&self, out: &Output, lang: Language) -> Result<String, Error> {
        let id = self.id.as_deref().unwrap_or_default();
        let ws = out.ws;
        let opts = &self.todo;
        let view = match self.command {
            TodoList => {
                let mut items = ws.todos()?;
                if let Some(status) = &self.status {
                    items.retain(|v| json!(v.todo.meta.status) == *status);
                }
                return Ok(self.rows(out, &items));
            }
            TodoShow => ws.todo(id)?,
            TodoNew => {
                let repos = self
                    .edits
                    .repositories
                    .as_deref()
                    .map_or_else(Vec::new, |s| {
                        s.split(',').map(|n| n.trim().into()).collect()
                    });
                ws.new_todo(
                    opts.target.as_deref().unwrap_or_else(|| ws.id().as_str()),
                    opts.title.as_deref().unwrap(),
                    &opts.expect,
                    repos,
                )?
            }
            TodoSync if opts.pull => {
                let store = git::GitStore::open(git::endpoint()?)?;
                return Ok(self.rows(out, &ws.pull_todos(&store)?));
            }
            op => {
                let current = ws.todo(id)?;
                let expected = self
                    .expected
                    .as_deref()
                    .map(|s| Revision::parse(s).map_err(|_| TodoError::Stale))
                    .transpose()?
                    .unwrap_or(current.revision.clone());
                if expected != current.revision {
                    return Err(TodoError::Stale.into());
                }
                if op == TodoPublish && current.todo.meta.status != TodoStatus::Open {
                    return Err(TodoError::State.into());
                }
                if op != TodoPublish && current.todo.meta.workspace_id != ws.id().as_str() {
                    return Err(TodoError::Target.into());
                }
                let url = git::endpoint()?;
                if self.dry_run {
                    let body = current.todo.markdown()?;
                    let path = current.todo.path();
                    return Ok(if self.json {
                        out.send(json!({"revision":expected,"store":url,"branch":"wk-todos","path":path,"body":body}))
                    } else {
                        format!("{url} · wk-todos · {path}\n{}\n{body}", expected.as_str())
                    });
                }
                let task;
                let action = match op {
                    TodoPublish => Action::Publish,
                    TodoClaim => Action::Claim(self.edits.owner.as_deref().unwrap_or("agent")),
                    TodoRelease => Action::Release,
                    TodoDismiss => Action::Dismiss(opts.reason.as_deref().unwrap()),
                    TodoPromote => {
                        task = TaskId::new(self.task.as_deref().unwrap())?;
                        Action::Promote(&task, lang)
                    }
                    TodoSync => {
                        ws.queue_completion(
                            &Workspace::todo_store_id(&url),
                            id,
                            &expected,
                            opts.result.as_deref(),
                            opts.evidence.as_deref(),
                        )?;
                        Action::Complete {
                            result: None,
                            evidence: None,
                        }
                    }
                    _ => unreachable!(),
                };
                let mut store = git::GitStore::open(url)?;
                ws.change_todo(&mut store, id, &expected, action)?
            }
        };
        if self.json {
            return Ok(out.send(json!(view)));
        }
        let mut text = self.rows(out, std::slice::from_ref(&view));
        text.push_str(&view.todo.markdown()?);
        if let Some(pending) = view.pending {
            writeln!(
                text,
                "{}\n{}",
                self.lang.text("Pending change", "待同步改动"),
                pending.markdown()?
            )
            .unwrap();
        }
        Ok(text)
    }
}
