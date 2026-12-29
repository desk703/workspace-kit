//! Private per-clone state. Only explicit Todo commands inspect these files.
use super::{Result, Todo, TodoError, TodoStatus, TodoView};
use crate::{Detail, Directory, Error, Lock, Status, TaskArea, TaskId, Workspace, valid_id};
use serde::{Deserialize, Serialize};
use std::time::{SystemTime, UNIX_EPOCH};

const STAGE: &str = ".wk-todo.tmp";
const CACHE_LIMIT: usize = 1024 * 1024;

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct Cache {
    pub record: Todo,
    pub store: Option<String>,
    pub held: Option<String>,
    pub last_sync: Option<u64>,
    // Durable intent. A lost reply is reconciled against this exact record.
    pub pending: Option<Todo>,
    pub completion_revision: Option<String>,
    pub conflict: bool,
}
pub(crate) fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}
impl Cache {
    pub fn draft(record: Todo) -> Self {
        Self {
            record,
            store: None,
            held: None,
            last_sync: None,
            pending: None,
            completion_revision: None,
            conflict: false,
        }
    }
    pub fn accept(&mut self, remote: Todo, store: &str) {
        if self.held != remote.meta.claim_id {
            self.held = None;
        }
        self.store = Some(store.to_string());
        self.record = remote;
        self.pending = None;
        self.completion_revision = None;
        self.last_sync = Some(now());
        self.conflict = false;
    }
    pub fn owns(&self) -> bool {
        self.held.is_some() && self.held == self.record.meta.claim_id
    }
    pub fn view(&self, ws: &Workspace) -> Result<TodoView> {
        let mut pending = self.pending.is_some();
        let mut conflict = self.conflict;
        let mut task_status = None;
        // The task itself is the durable completion queue. A process crash
        // after task update cannot lose the need to reconcile this binding.
        if self.owns() && self.record.meta.status == TodoStatus::Linked {
            match ws.bound_task(&self.record) {
                Ok(detail) => {
                    task_status = Some(detail.task.status);
                    pending |= detail.task.status == Status::Done;
                    conflict |= self
                        .completion_revision
                        .as_deref()
                        .is_some_and(|rev| rev != detail.revision.as_str());
                }
                Err(_) => conflict = true,
            }
        }
        Ok(TodoView {
            todo: self.record.clone(),
            revision: self.record.revision()?,
            sync_state: if conflict {
                "conflict"
            } else if pending {
                "pending"
            } else if self.last_sync.is_some() {
                "synced"
            } else {
                "local"
            },
            last_synced_at: self.last_sync,
            held_here: self.owns(),
            pending: self.pending.clone(),
            task_status,
        })
    }
    pub fn save(&self, ws: &Workspace, lock: &Lock) -> Result<()> {
        let text = serde_json::to_string_pretty(self).map_err(|_| TodoError::Invalid)?;
        ws.save_local(&format!("{}.json", self.record.meta.id), &text, lock)
    }
}

impl Workspace {
    pub(super) fn bound_task(&self, todo: &Todo) -> Result<Detail> {
        if todo.meta.workspace_id != self.id().as_str() {
            return Err(TodoError::Target.into());
        }
        let id = TaskId::new(todo.meta.task_ref.as_deref().ok_or(TodoError::Binding)?)?;
        let detail = match self.read_task(&id, TaskArea::Active) {
            Err(e) if e.missing() => self.read_task(&id, TaskArea::Archive)?,
            Ok(d) => {
                if self
                    .directory(&format!("archive/{}", id.as_str()))
                    .is_err_and(|e| e.missing())
                {
                    d
                } else {
                    return Err(TodoError::Binding.into());
                }
            }
            Err(e) => return Err(e),
        };
        if detail.task.source_todo.as_deref() != Some(&todo.meta.id) {
            return Err(TodoError::Binding.into());
        }
        Ok(detail)
    }

    fn todo_dir(&self) -> Result<Directory> {
        let local = self.dir.discovered_child("local", &self.config)?;
        local.discovered_child("todo", &self.config)
    }

    pub(crate) fn read_local(&self, name: &str) -> Result<String> {
        self.config.allow(name)?;
        let dir = self.todo_dir()?;
        dir.allow_entry(name, &self.config)?;
        Ok(dir.read(name, CACHE_LIMIT)?.0)
    }

    // All paths are resolved relative to pinned directories. Writes share
    // the workspace lock with task creation and config changes.
    pub(super) fn save_local(&self, name: &str, text: &str, lock: &Lock) -> Result<()> {
        if text.len() > CACHE_LIMIT {
            return Err(Error::TooLarge);
        }
        self.config.allow("local/todo")?;
        self.config.allow(name)?;
        self.config.allow(STAGE)?;
        let ensure = |parent: &Directory, child: &str| -> Result<Directory> {
            if parent.vacant(child)? {
                parent.with_new_dir(child, 0o700, |_| Ok(()))?;
            }
            parent.discovered_child(child, &self.config)
        };
        let dir = ensure(&ensure(&self.dir, "local")?, "todo")?;
        dir.allow_entry(name, &self.config)?;
        if !dir.vacant(name)? {
            dir.check_file(name)?;
        }
        Lock::with(&dir, STAGE, |file| {
            file.write(text, 0o600)?;
            self.checked_config()?;
            dir.same_directory(&self.todo_dir()?)?;
            lock.check()?;
            file.replace(name)
        })
    }

    pub(super) fn cached(&self, id: &str) -> Result<Cache> {
        if !valid_id(id) {
            return Err(TodoError::Invalid.into());
        }
        let text = self.read_local(&format!("{id}.json"))?;
        let cache: Cache = serde_json::from_str(&text).map_err(|_| TodoError::Invalid)?;
        if cache.record.meta.id != id {
            return Err(TodoError::Invalid.into());
        }
        cache.record.markdown()?;
        if let Some(next) = &cache.pending {
            next.markdown()?;
            if !next.same_source(&cache.record) {
                return Err(TodoError::Invalid.into());
            }
        }
        Ok(cache)
    }
    pub(super) fn caches(&self) -> Result<Vec<Cache>> {
        let dir = match self.todo_dir() {
            Err(e) if e.missing() => return Ok(vec![]),
            other => other?,
        };
        let mut entries = Vec::new();
        for name in dir.entries()? {
            let name = name.into_string().map_err(|_| Error::UnsafePath)?;
            if name.starts_with('.') || self.config.allow(&name).is_err() {
                continue;
            }
            if let Some(id) = name.strip_suffix(".json") {
                entries.push(self.cached(id)?);
            }
        }
        entries.sort_by(|a, b| a.record.meta.id.cmp(&b.record.meta.id));
        Ok(entries)
    }
}
