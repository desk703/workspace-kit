//! Local-first Todo handoff. Store I/O is always supplied explicitly by a caller.
mod cache;
mod record;
mod sync;

use crate::{Error, Result, Revision, Status, Workspace};
use cache::Cache;
pub(crate) use cache::now as timestamp;
pub(crate) use record::line;
pub use record::{LIMIT, Metadata, Todo, TodoStatus};
use serde::Serialize;
pub use sync::{Action, TodoStore};

#[derive(Debug)]
pub enum TodoError {
    Invalid,
    State,
    Target,
    RouteChanged,
    Stale,
    Binding,
    Store,
    Transport,
    Push,
    Pending,
}

impl TodoError {
    pub fn message(&self, zh: bool) -> &'static str {
        let (en, cn) = match self {
            Self::Invalid => (
                "Invalid Todo or routing data. Check IDs, single-line fields, status and references.",
                "待办或路由数据无效，请检查 ID、单行字段、状态和引用。",
            ),
            Self::State => (
                "This transition requires the correct state and claiming clone.",
                "请核对待办状态和认领它的本机副本。",
            ),
            Self::Target => (
                "Open the target workspace to handle this Todo.",
                "请在目标工作区处理该待办。",
            ),
            Self::RouteChanged => (
                "The shared routing catalog changed. Run wk todo sync --pull and review the destination.",
                "共享路由目录已变更。请运行 wk todo sync --pull 后重新核对目标。",
            ),
            Self::Stale => (
                "Todo conflict. Pull and review the current record before retrying.",
                "待办冲突，请拉取并核对最新记录后再决定是否重试。",
            ),
            Self::Binding => (
                "Cannot verify the unique task binding or completion. Check both task areas.",
                "无法核实唯一任务绑定或完成状态，请检查活动和归档任务。",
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
                "Git rejected the update or the reply was lost. Run wk todo sync --pull before retrying.",
                "Git 推送冲突或结果未知，请先运行 wk todo sync --pull 核实。",
            ),
            Self::Pending => (
                "A different change is pending. Pull and reconcile it first.",
                "尚有其他待同步的改动，请先拉取并核实。",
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

/// A read-only snapshot. A pending completion is derived from its bound card.
#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct TodoView {
    #[serde(flatten)]
    pub todo: Todo,
    pub revision: Revision,
    pub sync_state: &'static str,
    pub last_synced_at: Option<u64>,
    pub held_here: bool,
    /// Inspect an unacknowledged write before retrying it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pending: Option<Todo>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub task_status: Option<Status>,
}
impl Workspace {
    /// Save a private draft. Only explicitly supplied facts enter the payload.
    pub fn new_todo(
        &self,
        target: &str,
        title: &str,
        expect: &str,
        repos: Vec<String>,
    ) -> Result<TodoView> {
        let draft = Cache::draft(Todo::new(target, title, expect, repos)?);
        self.with_write_lock(|lock| {
            match self.cached(&draft.record.meta.id) {
                Err(e) if e.missing() => draft.save(self, lock)?,
                Err(e) => return Err(e),
                Ok(_) => return Err(TodoError::Stale.into()),
            }
            draft.view(self)
        })
    }
    pub fn todo(&self, id: &str) -> Result<TodoView> {
        self.checked_config()?;
        self.cached(id)?.view(self)
    }
    pub fn todos(&self) -> Result<Vec<TodoView>> {
        self.checked_config()?;
        self.caches()?
            .iter()
            .map(|entry| entry.view(self))
            .collect()
    }
    /// Stable local binding for a configured store. No credentials in cache files.
    pub fn todo_store_id(endpoint: &str) -> String {
        use sha2::{Digest, Sha256};
        format!("{:x}", Sha256::digest(endpoint.as_bytes()))
    }
}
