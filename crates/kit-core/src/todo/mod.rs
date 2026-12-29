//! Local drafts, shared Todos and one-way references from private tasks.
mod cache;
mod record;
mod sync;

use crate::{Error, Result, Workspace};
use cache::Cache;
pub use record::{LIMIT, Metadata, Todo, TodoStatus};
use serde::Serialize;
pub use sync::{Action, SyncReport, TodoStore};

#[derive(Debug)]
pub enum TodoError {
    Invalid,
    Archived,
    Target,
    Changed,
    Store,
    Transport,
    Push,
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
            Self::Target => (
                "Promote the Todo in its target workspace.",
                "请在目标工作区将待办转为任务。",
            ),
            Self::Changed => (
                "The shared Todo differs or is missing. Run wk todo sync and review before retrying.",
                "共享待办有变化或已移除。请用 wk todo sync 刷新后核对。",
            ),
            Self::Store => (
                "Set WK_TODO_STORE to the same trusted HTTPS Git URL or absolute bare repository path.",
                "请将 WK_TODO_STORE 设为同一受信任的 HTTPS Git 地址或裸仓库绝对路径。",
            ),
            Self::Transport => (
                "Cannot read or prepare the Todo store. Check Git, access and the wk-todos branch.",
                "无法读取或准备待办存储，请核对 Git、访问权限和 wk-todos 分支。",
            ),
            Self::Push => (
                "Could not confirm Git push. Run wk todo sync and review the shared record.",
                "未能确认推送结果，请运行 wk todo sync 后核对共享记录。",
            ),
            Self::TaskCreated => (
                "Local task created. Verify the Todo status and use wk todo update if needed. Do not create a second task.",
                "已在本机建卡。请核对待办状态，必要时用 wk todo update 补写，勿重复建卡。",
            ),
        };
        if zh { cn } else { en }
    }
}
impl From<TodoError> for Error {
    fn from(value: TodoError) -> Self {
        Error::Todo(value)
    }
}

#[derive(Serialize, Debug)]
pub struct TodoView {
    #[serde(flatten)]
    pub todo: Todo,
    pub published: bool,
}

impl Workspace {
    /// Save a draft locally even when a shared store is configured.
    pub fn new_todo(
        &self,
        target: &str,
        title: &str,
        background: &str,
        expect: &str,
        repos: Vec<String>,
    ) -> Result<TodoView> {
        let record = Todo::new(self.id().as_str(), target, title, background, expect, repos)?;
        let draft = Cache {
            record,
            store: None,
        };
        self.with_write_lock(|lock| {
            match self.cached(&draft.record.meta.id) {
                Err(e) if e.missing() => draft.save(self, lock)?,
                Err(e) => return Err(e),
                Ok(_) => return Err(TodoError::Invalid.into()),
            }
            Ok(draft.view())
        })
    }

    pub fn todo(&self, id: &str) -> Result<TodoView> {
        self.checked_config()?;
        Ok(self.cached(id)?.view())
    }

    pub fn todos(&self) -> Result<Vec<TodoView>> {
        self.checked_config()?;
        Ok(self.caches()?.into_iter().map(Cache::view).collect())
    }

    /// Keep only a local fingerprint of the user-selected endpoint.
    pub fn todo_store_id(endpoint: &str) -> String {
        use sha2::{Digest, Sha256};
        format!("{:x}", Sha256::digest(endpoint.as_bytes()))
    }
}
