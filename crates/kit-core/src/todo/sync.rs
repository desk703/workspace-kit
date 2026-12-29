use super::{Cache, Todo, TodoError as Failure, TodoStatus, TodoView};
use crate::{Change, Language, Result, TaskId, Workspace};
use serde::Serialize;
use std::collections::BTreeMap;

/// Explicit access to one user-selected store. Only Todo records cross this boundary.
pub trait TodoStore {
    fn identity(&self) -> &str;
    fn records(&self) -> Result<Vec<Todo>>;
    fn get(&self, target: &str, id: &str) -> Result<Option<Todo>>;
    fn put(&mut self, todo: &Todo) -> Result<()>;
    fn remove(&mut self, todo: &Todo) -> Result<()>;
}

pub enum Action<'a> {
    Publish,
    Update {
        status: Option<TodoStatus>,
        progress: Option<&'a str>,
        result: Option<&'a str>,
    },
    Promote(&'a TaskId, Language),
    Remove,
}

#[derive(Debug, Serialize, Default)]
pub struct SyncReport {
    /// Includes newly completed and dismissed items, even though the default list hides them.
    pub changed: Vec<TodoView>,
    pub removed: Vec<String>,
}

impl Todo {
    pub(super) fn concerns(&self, workspace: &str) -> bool {
        self.meta.workspace_id == workspace
            || self.meta.source_workspace_id.as_deref() == Some(workspace)
    }
}

impl Workspace {
    /// Read both incoming and outgoing records. A new checkout can recover the
    /// latter from sourceWorkspaceId without a task or an existing local cache.
    pub fn sync_todos(&self, store: &dyn TodoStore) -> Result<SyncReport> {
        let mut incoming = BTreeMap::new();
        for todo in store.records()? {
            if todo.concerns(self.id().as_str()) {
                todo.validate()?;
                if incoming.insert(todo.meta.id.clone(), todo).is_some() {
                    return Err(Failure::Invalid.into());
                }
            }
        }

        self.with_write_lock(|lock| {
            let mut removed = Vec::new();
            for cache in self.caches()? {
                let id = &cache.record.meta.id;
                match incoming.get(id) {
                    Some(item)
                        if cache.store.as_deref() != Some(store.identity())
                            || item.path() != cache.record.path() =>
                    {
                        return Err(Failure::Store.into());
                    }
                    Some(item) if item == &cache.record => {
                        incoming.remove(id);
                    }
                    None if cache.store.as_deref() == Some(store.identity()) => removed.push(cache),
                    _ => (),
                }
            }
            let mut report = SyncReport::default();
            for record in incoming.into_values() {
                let cache = Cache {
                    record,
                    store: Some(store.identity().into()),
                };
                cache.save(self, lock)?;
                report.changed.push(cache.view());
            }
            for cache in removed {
                cache.remove(self, lock)?;
                report.removed.push(cache.record.meta.id);
            }
            Ok(report)
        })
    }

    /// A draft stays private until publication. A shared edit must succeed in
    /// Git before it replaces the local copy. No Task is required for an update.
    pub fn change_todo(
        &self,
        id: &str,
        action: Action,
        store: Option<&mut dyn TodoStore>,
    ) -> Result<TodoView> {
        self.with_write_lock(|lock| {
            let mut cache = self.cached(id)?;
            let publishing = matches!(action, Action::Publish);
            if cache.store.is_some() || publishing {
                let remote = store.as_ref().ok_or(Failure::Store)?;
                if cache
                    .store
                    .as_deref()
                    .is_some_and(|s| s != remote.identity())
                {
                    return Err(Failure::Store.into());
                }
                let shared = remote.get(&cache.record.meta.workspace_id, id)?;
                if publishing && shared.as_ref() == Some(&cache.record) {
                    cache.store = Some(remote.identity().into());
                    cache.save(self, lock)?;
                    return Ok(cache.view());
                }
                if shared.as_ref() != cache.store.as_ref().map(|_| &cache.record) {
                    return Err(Failure::Changed.into());
                }
            } else if store.is_some() {
                return Err(Failure::Store.into());
            }

            let todo = &mut cache.record;
            match action {
                Action::Publish => (),
                Action::Remove => {
                    if let Some(remote) = store {
                        remote.remove(todo)?;
                    }
                    cache.remove(self, lock)?;
                    return Ok(cache.view());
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
                    todo.validate()?;
                }
                Action::Promote(task, lang) => {
                    if todo.meta.workspace_id != self.id().as_str() {
                        return Err(Failure::Target.into());
                    }
                    if todo.meta.status.archived() {
                        return Err(Failure::Archived.into());
                    }
                    todo.meta.status = TodoStatus::InProgress;
                    todo.validate()?;
                    let edits = Change {
                        repositories: Some(todo.meta.repos.join(",")),
                        ..Default::default()
                    };
                    self.task_editor().create_locked(
                        task,
                        "general",
                        lang,
                        &edits,
                        Some(todo),
                        lock,
                    )?;
                }
            }
            // Local task creation and publication cannot be a single operation.
            // Never hide an already-created card if Git or the cache write fails.
            let save = || -> Result<()> {
                if let Some(remote) = store {
                    remote.put(&cache.record)?;
                    cache.store = Some(remote.identity().into());
                }
                cache.save(self, lock)
            };
            if let Err(e) = save() {
                return Err(if matches!(action, Action::Promote(..)) {
                    Failure::TaskCreated.into()
                } else {
                    e
                });
            }
            Ok(cache.view())
        })
    }
}
