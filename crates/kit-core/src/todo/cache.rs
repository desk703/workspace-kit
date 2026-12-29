//! Private per-workspace drafts and last synchronized records.
use super::{Result, Todo, TodoError, TodoView};
use crate::{Directory, Error, Lock, Workspace, valid_id};
use serde::{Deserialize, Serialize};

const STAGE: &str = ".wk-todo.tmp";
const CACHE_LIMIT: usize = 1024 * 1024;

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Cache {
    pub record: Todo,
    pub store: Option<String>,
}

impl Cache {
    pub fn view(self) -> TodoView {
        TodoView {
            todo: self.record,
            published: self.store.is_some(),
        }
    }
    pub fn save(&self, ws: &Workspace, lock: &Lock) -> Result<()> {
        let text = serde_json::to_string_pretty(self).map_err(|_| TodoError::Invalid)?;
        ws.save_local(&format!("{}.json", self.record.meta.id), &text, lock)
    }
    pub fn remove(&self, ws: &Workspace, lock: &Lock) -> Result<()> {
        let name = format!("{}.json", self.record.meta.id);
        ws.config.allow(&name)?;
        let dir = ws.todo_dir()?;
        dir.allow_entry(&name, &ws.config)?;
        ws.checked_config()?;
        dir.same_directory(&ws.todo_dir()?)?;
        lock.check()?;
        dir.remove_file(&name)
    }
}

impl Workspace {
    fn todo_dir(&self) -> Result<Directory> {
        let local = self.dir.discovered_child("local", &self.config)?;
        local.discovered_child("todo", &self.config)
    }

    fn read_local(&self, name: &str) -> Result<String> {
        self.config.allow(name)?;
        let dir = self.todo_dir()?;
        dir.allow_entry(name, &self.config)?;
        Ok(dir.read(name, CACHE_LIMIT)?.0)
    }

    // All paths are resolved relative to pinned directories. Writes share
    // the workspace lock with task creation and config changes.
    fn save_local(&self, name: &str, text: &str, lock: &Lock) -> Result<()> {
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
        cache.record.validate()?;
        if !cache.record.concerns(self.id().as_str()) {
            return Err(TodoError::Invalid.into());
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
