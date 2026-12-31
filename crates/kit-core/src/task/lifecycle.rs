//! Operations on one task in the selected workspace. Never enter other workspaces,
//! invoke Git, execute checks, or follow a mapped repository to write task data.
use super::{CARD_LIMIT, TASK_LOCK, card};
use crate::files::FileType;
use crate::{
    Change, Detail, Directory, Error, Language, Result, Revision, Task, TaskArea, TaskId,
    Workspace, files::Staging,
};
use std::{collections::hash_map::RandomState, hash::BuildHasher};

fn instructions(language: Language) -> &'static str {
    language.text(include_str!("task.en.txt"), include_str!("task.zh-CN.txt"))
}

/// Explicit entry point for v2 task operations including registered repositories.
pub struct TaskEditor<'a>(pub(super) &'a Workspace);

impl Workspace {
    /// Borrow an editor for creation, revision-checked updates, archiving and restoration.
    pub fn task_editor(&self) -> TaskEditor<'_> {
        TaskEditor(self)
    }

    fn ensure_vacant(&self, area: &str, id: &TaskId) -> Result<()> {
        let dest = format!("{area}/{}", id.as_str());
        self.config.allow(&dest)?;
        match self.directory(area) {
            Ok(parent) if !parent.vacant(id.as_str())? => Err(Error::Occupied(dest)),
            Ok(_) => Ok(()),
            Err(e) if e.missing() => Ok(()),
            Err(e) => Err(e),
        }
    }

    fn with_area<T>(&self, area: &str, op: impl FnOnce(&Directory) -> Result<T>) -> Result<T> {
        match self.directory(area) {
            Ok(dir) => op(&dir),
            Err(e) if e.missing() => self.dir.with_new_dir(area, 0o755, op),
            Err(e) => Err(e),
        }
    }

    // Examine a whole directory before descending. A bare Git store or
    // separate gitdir has no .git marker. Never open file contents here.
    fn movable(&self, base: &str, root: &Directory) -> Result<()> {
        let mut pending = vec![String::new()];
        while let Some(rel) = pending.pop() {
            let child;
            let dir = if rel.is_empty() {
                root
            } else {
                child = root.child(&rel)?;
                &child
            };
            let entries = dir.entries()?;
            // The source is already present. Ask the filesystem which entry
            // names resolve to the reserved slots instead of folding all paths.
            if rel.is_empty() && !root.vacant(TASK_LOCK)? {
                return Err(Error::Busy(TASK_LOCK));
            }
            if !entries.is_empty()
                && !rel.is_empty()
                && !rel.contains('/')
                && (root.aliases(&rel, "repo")? || root.aliases(&rel, "repos")?)
            {
                return Err(Error::NestedCheckout);
            }
            for entry in entries {
                let name = entry.to_str().ok_or(Error::UnsafeMove)?;
                self.config.allow(name)?;
                let directory = match dir.kind(name)? {
                    FileType::Directory => true,
                    FileType::RegularFile => false,
                    _ => return Err(Error::UnsafeMove),
                };
                if name.eq_ignore_ascii_case(".git")
                    || name.eq_ignore_ascii_case("workspace-kit.json")
                {
                    return Err(Error::NestedCheckout);
                }
                if directory {
                    pending.push(if rel.is_empty() {
                        name.to_owned()
                    } else {
                        format!("{rel}/{name}")
                    });
                }
            }
            if !dir.vacant(".git")? || !dir.vacant("workspace-kit.json")? {
                return Err(Error::NestedCheckout);
            }
            if is_git_store(dir)? {
                let path = if rel.is_empty() {
                    base.to_owned()
                } else {
                    format!("{base}/{rel}")
                };
                return Err(Error::GitData(path));
            }
        }
        Ok(())
    }
}

fn is_git_store(dir: &Directory) -> Result<bool> {
    let file = |name| Ok::<_, Error>(dir.lookup(name)? == Some(FileType::RegularFile));
    let folder = |name| Ok::<_, Error>(dir.lookup(name)? == Some(FileType::Directory));
    Ok(file("HEAD")?
        && ((folder("objects")? && (folder("refs")? || folder("worktrees")?))
            || (file("commondir")? && file("gitdir")?)))
}

impl TaskEditor<'_> {
    /// Preview an active card. No locks are created. The revision refers to the input.
    pub fn preview(
        &self,
        id: &TaskId,
        edits: &Change,
        expected: Option<&Revision>,
    ) -> Result<Detail> {
        let ws = self.0;
        ws.checked_config()?;
        let (body, _) = ws
            .update_dir(id)?
            .read("TASK.md", CARD_LIMIT)
            .map_err(|e| e.at(&format!("task/{}/TASK.md", id.as_str())))?;
        ws.plan(id, edits, expected, &body)
    }

    /// Commit an active edit with the workspace and task locks. Pass the revision
    /// observed at read time to reject stale writes. Never retries a conflict.
    pub fn update(
        &self,
        id: &TaskId,
        edits: &Change,
        expected: Option<&Revision>,
    ) -> Result<Detail> {
        self.0.update_active(id, edits, expected)
    }

    /// Create a planned task. Status and next step are update-only fields.
    /// Both active and archived IDs must be visible and free.
    pub fn create(&self, id: &TaskId, kind: &str, lang: Language, edits: &Change) -> Result<Task> {
        if edits.status.is_some() || edits.next.is_some() {
            return Err(Error::InvalidChange);
        }
        self.0
            .with_write_lock(|lock| self.create_locked(id, kind, lang, edits, None, lock))
    }

    pub(crate) fn create_locked(
        &self,
        id: &TaskId,
        kind: &str,
        lang: Language,
        edits: &Change,
        source: Option<&crate::todo::Todo>,
        lock: &crate::Lock,
    ) -> Result<Task> {
        let ws = self.0;
        ws.ensure_vacant("task", id)?;
        ws.ensure_vacant("archive", id)?;
        let body = card::initial(id, kind, lang, edits, source)?;
        if body.len() > CARD_LIMIT {
            return Err(Error::TooLarge);
        }
        let task = Task::parse(id, &body)?;
        ws.validate_references(&task)?;
        for path in ["TASK.md", "AGENTS.md"] {
            ws.config.allow(path)?;
        }
        let stage = format!(".wk-{:016x}", RandomState::new().hash_one(id));
        ws.config.allow(&stage)?;
        ws.with_area("task", |parent| {
            parent.with_new_dir(&stage, 0o700, |dir| {
                Staging::with(dir, |pending| {
                    pending.write("TASK.md", &body)?;
                    pending.write("AGENTS.md", instructions(lang))?;
                    // Check both literal exclusions and the names on the target volume.
                    for name in ["TASK.md", "AGENTS.md"] {
                        dir.allow_entry(name, &ws.config)?;
                    }
                    ws.checked_config()?;
                    parent.same_directory(&ws.directory("task")?)?;
                    dir.same_directory(&parent.child(&stage)?)?;
                    ws.ensure_vacant("archive", id)?;
                    ws.validate_references(&task)?;
                    lock.check()?;
                    pending.check()?;
                    parent.rename_new(&stage, parent, id.as_str())
                })
            })
        })?;
        Ok(task)
    }

    /// Move an entire active directory into the archive without changing its card.
    pub fn archive(&self, id: &TaskId) -> Result<Task> {
        self.move_task(id, TaskArea::Active)
    }

    /// Restore a task to the active area. Never overwrite an occupied destination.
    pub fn restore(&self, id: &TaskId) -> Result<Task> {
        self.move_task(id, TaskArea::Archive)
    }

    fn move_task(&self, id: &TaskId, from: TaskArea) -> Result<Task> {
        let ws = self.0;
        let source = from.directory();
        let target = if from == TaskArea::Active {
            "archive"
        } else {
            "task"
        };
        let base = format!("{source}/{}", id.as_str());
        ws.with_write_lock(|lock| {
            let parent = ws.directory(source)?;
            let dir = ws.directory(&base)?;
            let (mut task, body) = ws.card(source, id)?;
            if !task.task_copies.is_empty() {
                return Err(Error::CopiesInUse(id.as_str().into()));
            }
            ws.guide(&format!("{base}/AGENTS.md"))?;
            ws.ensure_vacant(target, id)?;
            ws.movable(&base, &dir)?;
            ws.with_area(target, |dest| {
                ws.checked_config()?;
                parent.same_directory(&ws.directory(source)?)?;
                dir.same_directory(&ws.directory(&base)?)?;
                dest.same_directory(&ws.directory(target)?)?;
                dir.allow_entry("TASK.md", &ws.config)?;
                dir.allow_entry("AGENTS.md", &ws.config)?;
                if dir.read("TASK.md", CARD_LIMIT)?.0 != body {
                    return Err(Error::Conflict);
                }
                dir.check_file("AGENTS.md")?;
                ws.movable(&base, &dir)?;
                lock.check()?;
                parent.rename_new(id.as_str(), dest, id.as_str())
            })?;
            task.archived = target == "archive";
            task.path = format!("{target}/{}/TASK.md", id.as_str());
            Ok(task)
        })
    }
}
