//! Local Todo commands.
use crate::{Command, Command::*, Options, output::Output};
use kit_core::{
    Error, Language, TaskArea, TaskId,
    todo::{Action, Todo, TodoStatus},
};
use serde_json::json;
use std::fmt::Write;

#[derive(Default)]
pub(super) struct TodoOptions {
    pub target: Option<String>,
    pub title: Option<String>,
    pub background: String,
    pub expect: String,
    pub progress: Option<String>,
    pub result: Option<String>,
    pub status: Option<TodoStatus>,
}

impl Command {
    pub(super) fn todo(self) -> bool {
        matches!(
            self,
            TodoNew | TodoList | TodoShow | TodoPromote | TodoUpdate | TodoRemove
        )
    }
}

impl Options {
    pub(super) fn validate_todo(&mut self) -> Result<(), String> {
        let missing = |v: &Option<String>| v.as_deref().is_none_or(|s| s.trim().is_empty());
        if let Some(status) = &self.status {
            self.todo.status = Some(serde_json::from_value(json!(status)).map_err(|_| {
                self.lang.text(
                    "Invalid Todo status. Use open, in_progress, done or dismissed.",
                    "待办状态只接受 open、in_progress、done 或 dismissed。",
                )
            })?);
        }
        let invalid = match self.command {
            TodoNew => missing(&self.todo.title),
            TodoList => {
                self.filter.area == TaskArea::Archive
                    && self.todo.status.is_some_and(|s| !s.archived())
            }
            op => {
                missing(&self.id)
                    || op == TodoPromote && missing(&self.task)
                    || op == TodoUpdate
                        && self.todo.status.is_none()
                        && self.todo.progress.is_none()
                        && self.todo.result.is_none()
            }
        };
        if invalid {
            return Err(self
                .lang
                .text(
                    "Check the required ID and options with wk todo --help.",
                    "请用 wk todo --help 核对 ID 和必填选项。",
                )
                .into());
        }
        Ok(())
    }

    fn rows(items: &[Todo]) -> String {
        let mut text = String::new();
        for todo in items {
            let m = &todo.meta;
            writeln!(
                text,
                "[{}] {} · {}  {}",
                json!(m.status).as_str().unwrap(),
                m.id,
                m.workspace_id,
                todo.title
            )
            .unwrap();
        }
        text
    }

    pub(super) fn todo(&self, out: &Output, lang: Language) -> Result<String, Error> {
        let id = self.id.as_deref().unwrap_or_default();
        let ws = out.ws;
        let opts = &self.todo;
        let todo = match self.command {
            TodoList => {
                let mut items = ws.todos()?;
                items.retain(|v| {
                    let status = v.meta.status;
                    match opts.status {
                        Some(selected) => status == selected,
                        None => status.archived() == (self.filter.area == TaskArea::Archive),
                    }
                });
                return Ok(if self.json {
                    out.send(json!(items))
                } else if items.is_empty() {
                    self.lang.text("No Todos\n", "暂无待办\n").into()
                } else {
                    Self::rows(&items)
                });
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
                    &opts.background,
                    &opts.expect,
                    repos,
                    lang,
                )?
            }
            TodoRemove => ws.change_todo(id, Action::Remove)?,
            TodoUpdate => ws.change_todo(
                id,
                Action::Update {
                    status: opts.status,
                    progress: opts.progress.as_deref(),
                    result: opts.result.as_deref(),
                },
            )?,
            TodoPromote => {
                let task = TaskId::new(self.task.as_deref().unwrap())?;
                ws.change_todo(id, Action::Promote(&task, lang))?
            }
            _ => unreachable!(),
        };
        if self.command == TodoRemove {
            return Ok(if self.json {
                out.send(json!({"removed":id}))
            } else {
                format!("{} {id}\n", self.lang.text("Removed", "已移除"))
            });
        }
        if self.json {
            let mut data = json!(todo);
            if self.command == TodoPromote {
                data["taskId"] = json!(self.task);
            }
            return Ok(out.send(data));
        }
        let mut text = Self::rows(std::slice::from_ref(&todo));
        if self.command == TodoPromote {
            writeln!(
                text,
                "{} {}",
                self.lang.text("Created local task", "已创建本机任务"),
                self.task.as_deref().unwrap()
            )
            .unwrap();
        }
        text.push_str(&todo.markdown(lang)?);
        Ok(text)
    }
}
