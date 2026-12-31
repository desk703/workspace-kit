//! The card, its inventory, material references and guarded lifecycle.
mod card;
mod inventory;
mod lifecycle;
mod materials;
mod summary;
mod versions;
use crate::{CheckIssue, Directory, Error, Lock, Result, Validation, Workspace};
pub use card::{Change, Revision, Status, Task, TaskId};
pub use inventory::{Filter, Inventory, ReferenceIssue, TaskArea};
pub use lifecycle::TaskEditor;
use std::collections::{HashMap, HashSet};
pub use summary::{Summary, Warning};
pub use versions::{RepositoryVersion, Snapshot, VersionIssue, Versions};

pub(crate) const TASK_LOCK: &str = ".wk-update.lock";
const CARD_LIMIT: usize = 16 << 20;

/// The body is present for a full read or preview. A preview keeps the input revision.
#[derive(Debug)]
pub struct Detail {
    /// Parsed metadata for the returned or proposed card.
    pub task: Task,
    /// Revision to pass to the next conditional edit. A preview keeps the original revision.
    pub revision: Revision,
    /// Full Markdown for reads and previews. Startup views and committed updates omit it.
    pub body: Option<String>,
}
impl Detail {
    /// Extract a conservative handoff from the exact bytes returned by a read.
    pub fn summary(&self) -> Result<Summary> {
        self.body
            .as_deref()
            .map(summary::parse)
            .ok_or(Error::InvalidCard)
    }
}

impl Workspace {
    /// Infer an active-area ID from the discovery path after checking the workspace.
    /// Returns [`Error::NoTask`] outside `task/<id>`. Call [`Self::read`] to load the card.
    pub fn current_task(&self) -> Result<TaskId> {
        self.checked_config()?;
        self.task_at_location()
    }

    pub(crate) fn task_at_location(&self) -> Result<TaskId> {
        let mut parts = self.location.split('/');
        if parts.next() != Some("task") {
            return Err(Error::NoTask);
        }
        TaskId::new(parts.next().ok_or(Error::NoTask)?)
    }

    pub(crate) fn card(&self, area: &str, id: &TaskId) -> Result<(Task, String)> {
        let relative = format!("{area}/{}", id.as_str());
        let path = format!("{relative}/TASK.md");
        self.config.allow(&path)?;
        let parent = self.directory(&relative)?;
        parent.allow_entry("TASK.md", &self.config)?;
        let (body, _) = parent
            .read("TASK.md", CARD_LIMIT)
            .map_err(|e| e.at(&path))?;
        let mut task = Task::parse(id, &body).map_err(|e| e.at(&path))?;
        if area == "archive" {
            task.archived = true;
            task.path = path;
        }
        Ok((task, body))
    }

    pub(crate) fn read_at(&self, area: &str, id: &TaskId) -> Result<Detail> {
        let (task, body) = self.card(area, id)?;
        Ok(Detail {
            task,
            revision: Revision::of(&body),
            body: Some(body),
        })
    }

    /// Read an active task. Invalid, excluded and linked paths fail closed.
    pub fn read(&self, id: &TaskId) -> Result<Detail> {
        self.checked_config()?;
        self.read_at("task", id)
    }

    /// Read a task in the selected area. Archive reads require an explicit ID.
    pub fn read_task(&self, id: &TaskId, area: TaskArea) -> Result<Detail> {
        self.checked_config()?;
        self.read_at(area.directory(), id)
    }

    fn plan(
        &self,
        id: &TaskId,
        edits: &Change,
        expected: Option<&Revision>,
        body: &str,
    ) -> Result<Detail> {
        let revision = Revision::of(body);
        if expected.is_some_and(|v| v != &revision) {
            return Err(Error::Conflict);
        }
        let new_body = card::edit(id, body, edits)?;
        if new_body.len() > CARD_LIMIT {
            return Err(Error::TooLarge);
        }
        let task = Task::parse(id, &new_body)?;
        self.validate_references(&task)?;
        Ok(Detail {
            task,
            revision,
            body: Some(new_body),
        })
    }

    fn validate_references(&self, task: &Task) -> Result<()> {
        self.check_references(task, &mut Default::default())
            .map_err(|problem| match problem {
                ReferenceIssue::Protected => Error::Excluded,
                other => Error::Reference(Box::new(other)),
            })
    }

    pub(crate) fn update_dir(&self, id: &TaskId) -> Result<Directory> {
        let relative = format!("task/{}", id.as_str());
        self.config.allow(&format!("{relative}/TASK.md"))?;
        self.config.allow(&format!("{relative}/{TASK_LOCK}"))?;
        let parent = self.directory(&relative)?;
        parent.allow_entry("TASK.md", &self.config)?;
        parent.allow_entry(TASK_LOCK, &self.config)?;
        Ok(parent)
    }

    /// Validate an edit and return the proposed body without locking or writing.
    /// `None` accepts the current revision. A preview does not reserve that revision.
    pub fn preview(
        &self,
        id: &TaskId,
        edits: &Change,
        expected: Option<&Revision>,
    ) -> Result<Detail> {
        self.task_editor().preview(id, edits, expected)
    }

    /// Serialize with other writers and replace the card after full validation.
    /// Pass the original revision to reject changes since the caller's last read.
    /// Passing `None` skips the comparison with the caller's previous read.
    /// On success the returned [`Detail`] carries the new revision and no body.
    /// A cleanup error after replacement requires re-reading the card before retrying.
    pub fn update(
        &self,
        id: &TaskId,
        edits: &Change,
        expected: Option<&Revision>,
    ) -> Result<Detail> {
        self.task_editor().update(id, edits, expected)
    }

    fn update_active(
        &self,
        id: &TaskId,
        edits: &Change,
        expected: Option<&Revision>,
    ) -> Result<Detail> {
        self.with_write_lock(|workspace_lock| {
            let parent = self.update_dir(id)?;
            let path = format!("task/{}/TASK.md", id.as_str());
            parent.check_file("TASK.md").map_err(|e| e.at(&path))?;
            Lock::with(&parent, TASK_LOCK, |staging| {
                let (original, mode) = parent
                    .read("TASK.md", CARD_LIMIT)
                    .map_err(|e| e.at(&path))?;
                let mut detail = self.plan(id, edits, expected, &original)?;
                if mode & 0o222 == 0 {
                    return Err(Error::ReadOnly);
                }
                let output = detail.body.take().ok_or(Error::InvalidChange)?;
                staging.write(&output, mode)?;
                self.checked_config()?;
                parent.same_directory(&self.update_dir(id)?)?;
                self.validate_references(&detail.task)?;
                workspace_lock.check()?;
                let (current, current_mode) = parent
                    .read("TASK.md", CARD_LIMIT)
                    .map_err(|e| e.at(&path))?;
                if current != original || current_mode != mode {
                    return Err(Error::Conflict);
                }
                staging.replace("TASK.md")?;
                detail.revision = Revision::of(&output);
                Ok(detail)
            })
        })
    }
    pub(crate) fn check_tasks(&self, report: &mut Validation, git: bool) -> Result<()> {
        let mut seen = HashSet::new();
        let mut parents = HashMap::new();
        for area in ["task", "archive"] {
            let scan = self.scan(area);
            for issue in scan.issues {
                report.add(area, CheckIssue::TaskDirectory(issue));
            }
            for name in scan.names {
                let id = TaskId::new(&name)?;
                let base = format!("{area}/{name}");
                if !seen.insert(id.clone()) {
                    report.add(&base, CheckIssue::Duplicate(id.clone()));
                }
                self.check_guide(
                    report,
                    &format!("{base}/AGENTS.md"),
                    CheckIssue::TaskStructure,
                );
                let path = format!("{base}/TASK.md");
                match self.card(area, &id) {
                    Err(error) => report.add(path, CheckIssue::Card(error)),
                    Ok((task, body)) => {
                        self.check_materials(report, &base, &body);
                        if let Err(e) = self.read_versions(&task)
                            && !matches!(e, Error::Excluded)
                        {
                            report.add(format!("{base}/versions.json"), CheckIssue::Versions(e));
                        }
                        if let Err(problem) = self.check_references(&task, &mut parents) {
                            report.add(path, CheckIssue::Reference(problem));
                        } else if area == "task" && git && !task.repositories.is_empty() {
                            self.check_repositories(report, Some(&task))?;
                        } else if area == "task"
                            && let Some(warning) = self.layout_warning(&task, false)
                        {
                            report.add(format!("{base}/repos"), CheckIssue::Checkout(warning));
                        }
                    }
                }
                self.optional_directories(
                    report,
                    &format!("{base}/"),
                    &["docs", "repos", "test", "local", "output"],
                    CheckIssue::TaskStructure,
                );
            }
        }
        Ok(())
    }

    fn check_materials(&self, report: &mut Validation, base: &str, body: &str) {
        let mut seen = HashSet::new();
        materials::visit(body, |name| {
            if !seen.insert(name) {
                return;
            }
            let path = format!("{base}/{name}");
            if let Err(e) = self.guide(&path)
                && !matches!(e, Error::Excluded)
            {
                report.add(path, CheckIssue::Material);
            }
        });
    }
}
