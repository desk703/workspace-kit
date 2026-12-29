//! Local Markdown Todos and optional promotion to a task in this workspace.
mod record;

use crate::{Change, Directory, Error, Language, Lock, Result, TaskId, Workspace, valid_id};
pub use record::{LIMIT, Metadata, Todo, TodoStatus};

const STAGE: &str = ".wk-todo.tmp";

#[derive(Debug)]
pub enum TodoError {
    Invalid,
    Archived,
    Size,
    ReadOnly,
    TaskCreated,
}

impl TodoError {
    pub fn message(&self, zh: bool) -> &'static str {
        let (en, cn) = match self {
            Self::Invalid => (
                "Invalid Todo. Check IDs, title, status and section headings.",
                "待办无效，请检查 ID、标题、状态和段落标题。",
            ),
            Self::Archived => (
                "Reopen this Todo before creating a task.",
                "请先重新开放这条待办，然后再建卡。",
            ),
            Self::Size => (
                "Expected a UTF-8 Todo of at most 64 KiB.",
                "待办需使用 UTF-8 编码且不超过 64 KiB。",
            ),
            Self::ReadOnly => ("The Todo is read-only.", "待办文件只读。"),
            Self::TaskCreated => (
                "Local task created. Check the Todo status before retrying. Do not create a second task.",
                "已在本机建卡。请核对待办状态，必要时用 wk todo update 补写，勿重复建卡。",
            ),
        };
        if zh { cn } else { en }
    }
}
impl From<TodoError> for Error {
    fn from(reason: TodoError) -> Self {
        Self::Todo(reason)
    }
}

pub enum Action<'a> {
    Update {
        status: Option<TodoStatus>,
        progress: Option<&'a str>,
        result: Option<&'a str>,
    },
    Promote(&'a TaskId, Language),
    Remove,
}

impl Workspace {
    fn todo_dir(&self) -> Result<Directory> {
        self.dir.discovered_child("todo", &self.config)
    }

    fn todo_file(&self, dir: &Directory, id: &str) -> Result<(String, u32)> {
        if !valid_id(id) {
            return Err(TodoError::Invalid.into());
        }
        let name = format!("{id}.md");
        dir.allow_entry(&name, &self.config)?;
        dir.read(&name, LIMIT).map_err(|e| {
            let reason = match e {
                Error::TooLarge | Error::InvalidEncoding => Error::Todo(TodoError::Size),
                e => e,
            };
            reason.at(&format!("todo/{name}"))
        })
    }

    fn read_todo(&self, dir: &Directory, id: &str) -> Result<Todo> {
        let (body, _) = self.todo_file(dir, id)?;
        Todo::parse(&body, id).map_err(|e| e.at(&format!("todo/{id}.md")))
    }

    pub fn todo(&self, id: &str) -> Result<Todo> {
        self.checked_config()?;
        self.read_todo(&self.todo_dir()?, id)
    }

    pub fn todos(&self) -> Result<Vec<Todo>> {
        self.checked_config()?;
        let dir = match self.todo_dir() {
            Err(e) if e.missing() => return Ok(Vec::new()),
            other => other?,
        };
        let mut items = Vec::new();
        for name in dir.entries()? {
            let name = name.into_string().map_err(|_| Error::UnsafePath)?;
            if let Some(id) = name.strip_suffix(".md")
                && valid_id(id)
                && self.config.allow(&name).is_ok()
            {
                items.push(self.read_todo(&dir, id)?);
            }
        }
        items.sort_by(|a, b| a.meta.id.cmp(&b.meta.id));
        Ok(items)
    }

    /// The target identifies responsibility. All operations use the selected root.
    pub fn new_todo(
        &self,
        target: &str,
        title: &str,
        background: &str,
        expect: &str,
        repos: Vec<String>,
        lang: Language,
    ) -> Result<Todo> {
        let todo = Todo::new(self.id().as_str(), target, title, background, expect, repos)?;
        let body = todo.markdown(lang)?;
        self.config.allow(&todo.path())?;
        self.config.allow(STAGE)?;
        self.with_write_lock(|lock| {
            let write = |dir: &Directory| {
                let name = format!("{}.md", todo.meta.id);
                Lock::with(dir, STAGE, |file| {
                    file.write(&body, 0o600)?;
                    self.checked_config()?;
                    dir.same_directory(&self.todo_dir()?)?;
                    dir.allow_entry(&name, &self.config)?;
                    lock.check()?;
                    file.install_new(&name)
                })
            };
            match self.todo_dir() {
                Ok(dir) => write(&dir),
                Err(e) if e.missing() => self.dir.with_new_dir("todo", 0o700, write),
                Err(e) => Err(e),
            }
        })?;
        Ok(todo)
    }

    pub fn change_todo(&self, id: &str, action: Action<'_>) -> Result<Todo> {
        self.with_write_lock(|lock| {
            let dir = self.todo_dir()?;
            let original = self.todo_file(&dir, id)?;
            let (mut todo, language) = Todo::document(&original.0, id)
                .map_err(|e| e.at(&format!("todo/{id}.md")))?;
            if original.1 & 0o222 == 0 {
                return Err(TodoError::ReadOnly.into());
            }
            let name = format!("{id}.md");
            let check = || {
                self.checked_config()?;
                dir.same_directory(&self.todo_dir()?)?;
                if self.todo_file(&dir, id)? != original {
                    return Err(Error::Conflict);
                }
                lock.check()
            };
            let promote = match action {
                Action::Remove => {
                    check()?;
                    dir.remove_file(&name)?;
                    return Ok(todo);
                }
                Action::Update {
                    status,
                    progress,
                    result,
                } => {
                    if let Some(status) = status {
                        todo.meta.status = status;
                    }
                    if let Some(value) = progress {
                        todo.progress = value.trim().into();
                    }
                    if let Some(value) = result {
                        todo.result = value.trim().into();
                    }
                    None
                }
                Action::Promote(task, lang) => {
                    if todo.meta.status.archived() {
                        return Err(TodoError::Archived.into());
                    }
                    todo.meta.status = TodoStatus::InProgress;
                    Some((task, lang))
                }
            };
            let body = todo.markdown(language)?;
            self.config.allow(STAGE)?;
            Lock::with(&dir, STAGE, |file| {
                file.write(&body, original.1)?;
                check()?;
                if let Some((task, lang)) = promote {
                    let edits = Change {
                        repositories: Some(todo.meta.repos.join(",")),
                        ..Default::default()
                    };
                    self.task_editor().create_locked(
                        task,
                        "general",
                        lang,
                        &edits,
                        Some(&todo),
                        lock,
                    )?;
                    // The task and Todo are separate files. Never hide a created card.
                    check()
                        .and_then(|()| file.replace(&name))
                        .map_err(|_| Error::Todo(TodoError::TaskCreated))
                } else {
                    file.replace(&name)
                }
            })?;
            Ok(todo)
        })
    }
}
