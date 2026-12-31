//! Registration, checkout identity and task copy selection.
use crate::files::FileType;
use crate::{
    CheckIssue, Error, Filter, RegistrationIssue, Result, Task, TaskArea, Validation, Workspace,
};
use std::{collections::BTreeMap, path::PathBuf};
/// Why a checkout path or an explicitly requested Git status could not be verified.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RepositoryWarning {
    /// Workspace policy prevents access.
    Excluded,
    /// The task contains an ambiguous legacy `repo/` directory.
    Ambiguous,
    /// An undeclared or invalid entry exists under the task's `repos/` directory.
    UnexpectedEntry(String),
    /// A required task-local checkout directory is absent.
    MissingCopy,
    /// A required copy lacks a Git marker.
    MissingGit,
    /// The selected checkout lacks the expected Git marker.
    MissingCheckout,
    /// The Git worktree registration could not be confirmed.
    Registration,
    /// Git reports a different checkout root.
    Root,
    /// The origin could not be matched to the registered repository identity.
    Origin,
    /// Git could not report working tree status.
    Status,
    /// A shared override targets the workspace root or a task area.
    InvalidMapping,
    /// A link prevents resolving the checkout safely.
    Symlink,
    /// A directory was expected at the given location.
    NotDirectory(String),
    /// The checkout could not be inspected.
    Inaccessible,
}

/// An unverified checkout hint. Required copies never fall back to a shared checkout.
#[derive(Debug)]
pub struct Repository {
    /// Workspace registration key.
    pub name: String,
    /// Registered `owner/repository` identity.
    pub id: String,
    /// Workspace-relative checkout location before local overrides, empty if withheld.
    pub declared: String,
    /// The task requires its own checkout for this key.
    pub task_copy: bool,
    /// A local override was selected for the shared checkout.
    pub mapped: bool,
    /// Absolute checkout hint. Presence alone does not verify the Git identity.
    pub path: Option<PathBuf>,
    /// Reason resolution or the requested status check could not be completed.
    pub warning: Option<RepositoryWarning>,
    /// Populated by [`Workspace::repository_status`] for a verified checkout.
    pub status: Option<GitStatus>,
    /// Present only for explicit task status when a version record exists.
    pub expected: Option<crate::RepositoryVersion>,
}

/// An explicit comparison of a local checkout with a task's recorded commit.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum VersionComparison {
    Matched,
    Different,
    Modified,
    Missing,
    Unavailable,
}

impl Repository {
    /// Compare against the recorded commit. A dirty tree never counts as a match.
    pub fn comparison(&self) -> Option<VersionComparison> {
        use RepositoryWarning::{MissingCheckout, MissingCopy, MissingGit};
        use VersionComparison::*;
        let expected = self.expected.as_ref()?;
        Some(match (&self.status, &self.warning) {
            (_, Some(MissingCheckout | MissingCopy | MissingGit)) => Missing,
            (_, Some(_)) | (None, _) => Unavailable,
            (Some(head), _) if head.modified => Modified,
            (Some(head), _) if head.commit == expected.commit => Matched,
            _ => Different,
        })
    }
}

/// Local Git snapshot from an explicit status request. No remotes are fetched.
#[derive(Debug, Default)]
pub struct GitStatus {
    /// Git reported changes or untracked files. Snapshot comparisons include submodule changes.
    pub modified: bool,
    /// Branch name or the detached HEAD indicator.
    pub branch: String,
    /// HEAD object ID or the initial branch indicator.
    pub commit: String,
    /// Tracking branch, empty when unavailable.
    pub upstream: String,
    /// Git's ahead and behind counts, such as `+2 -1`, when available.
    pub difference: String,
}

fn layout_error(error: Error) -> RepositoryWarning {
    match error {
        Error::At { path, source } if matches!(*source, Error::NotDirectory) => {
            RepositoryWarning::NotDirectory(path)
        }
        _ => RepositoryWarning::Inaccessible,
    }
}

impl Workspace {
    pub(crate) fn registered(&self, key: &str) -> bool {
        self.config.repositories.contains_key(key)
    }
    pub(crate) fn check_registry(&self, report: &mut Validation) {
        self.optional_directories(report, "", &["repos"], CheckIssue::Structure);
        for key in self.config.local.repositories.keys() {
            if !self.registered(key) {
                report.add(
                    "workspace-kit.local.json",
                    CheckIssue::UnregisteredRepository(key.clone()),
                );
            }
        }
    }
    /// Register an owner/repository identity without opening the checkout.
    pub fn add_repository(&mut self, key: &str, id: &str) -> Result<()> {
        self.edit_shared(key, |_, shared| {
            if shared.repositories.insert(key.into(), id.into()).is_some() {
                return Err(RegistrationIssue::Duplicate(key.into()).into());
            }
            Ok(())
        })
    }

    /// Remove a declaration only after a complete inventory of all references.
    pub fn remove_repository(&mut self, key: &str) -> Result<()> {
        self.edit_shared(key, |ws, shared| {
            shared
                .repositories
                .remove(key)
                .ok_or_else(|| Error::UnknownRepository(key.into()))?;
            ws.require_unused(key)
        })
    }

    fn require_unused(&self, key: &str) -> Result<()> {
        let used = |path: String| {
            Error::from(RegistrationIssue::InUse {
                name: key.into(),
                path,
            })
        };
        if self.config.local.repositories.contains_key(key) {
            return Err(used("workspace-kit.local.json".into()));
        }
        for area in [TaskArea::Active, TaskArea::Archive] {
            let inventory = self.inventory(&Filter {
                area,
                ..Filter::default()
            })?;
            if inventory.incomplete() {
                return Err(RegistrationIssue::Incomplete("task").into());
            }
            for task in inventory.tasks {
                if task.repositories.iter().any(|name| name == key) {
                    return Err(used(task.path));
                }
            }
        }
        Ok(())
    }

    /// Borrow the shared map of repository keys to `owner/repository` IDs after revalidating the workspace.
    pub fn registrations(&self) -> Result<&BTreeMap<String, String>> {
        self.checked_config()?;
        Ok(&self.config.repositories)
    }

    pub(crate) fn layout_warning(
        &self,
        task: &Task,
        require_complete: bool,
    ) -> Option<RepositoryWarning> {
        use RepositoryWarning as W;
        let base = format!("task/{}", task.id.as_str());
        match self.directory(&format!("{base}/repo")) {
            Ok(_) => return Some(W::Ambiguous),
            Err(Error::Excluded) if !require_complete => (),
            Err(Error::Excluded) => return Some(W::Excluded),
            Err(e) if e.missing() => (),
            Err(e) => return Some(layout_error(e)),
        }
        let copies = format!("{base}/repos");
        let dir = match self.directory(&copies) {
            Ok(dir) => dir,
            Err(Error::Excluded) if !require_complete => return None,
            Err(Error::Excluded) => return Some(W::Excluded),
            Err(e) if e.missing() => return None,
            Err(e) => return Some(layout_error(e)),
        };
        let Ok(entries) = dir.entries() else {
            return Some(W::Inaccessible);
        };
        for entry in entries {
            let Ok(name) = entry.into_string() else {
                return Some(W::Inaccessible);
            };
            if self.config.allow(&name).is_err() {
                if require_complete {
                    return Some(W::Excluded);
                }
                continue;
            }
            if !matches!(dir.kind(&name), Ok(FileType::Directory))
                || !task.task_copies.contains(&name)
            {
                return Some(W::UnexpectedEntry(format!("{copies}/{name}")));
            }
        }
        None
    }

    fn repository_path(
        &self,
        row: &mut Repository,
        task_dir: &str,
    ) -> std::result::Result<PathBuf, RepositoryWarning> {
        use RepositoryWarning as W;
        if self.config.allow(task_dir).is_err() || self.config.allow(&row.declared).is_err() {
            return Err(W::Excluded);
        }
        if row.task_copy {
            match self.directory(task_dir) {
                Ok(_) => (),
                Err(Error::Excluded) => return Err(W::Excluded),
                Err(e) if e.missing() => return Err(W::MissingCopy),
                Err(e) => return Err(layout_error(e)),
            }
        }
        let local = self
            .config
            .local
            .repositories
            .get(&row.name)
            .filter(|_| !row.task_copy);
        row.mapped = local.is_some();
        let name = local.unwrap_or(&row.declared);
        let path = self.target(name).map_err(|_| W::Inaccessible)?;
        if row.mapped
            && (path == self.root
                || path.starts_with(self.root.join("task"))
                || path.starts_with(self.root.join("archive")))
        {
            return Err(W::InvalidMapping);
        }
        match self
            .mapped_directory(&path, ".git")
            .and_then(|dir| dir.kind(".git"))
        {
            Err(Error::Excluded) => Err(W::Excluded),
            Ok(FileType::Symlink) => Err(W::Symlink),
            Ok(_) => Ok(path),
            Err(e) if e.missing() && row.task_copy => Err(W::MissingGit),
            Err(e) if e.missing() => Ok(path),
            Err(Error::UnsafePath) => Err(W::Symlink),
            Err(_) => Err(W::Inaccessible),
        }
    }

    /// Inspect declared paths without running Git. Pass a task to require its
    /// associations and checkouts. An explicit None selects shared registrations.
    pub fn checkouts(
        &self,
        name: Option<&str>,
        task: Option<&crate::TaskId>,
    ) -> Result<Vec<Repository>> {
        self.checked_config()?;
        let task = task.map(|id| self.card("task", id)).transpose()?;
        self.resolve(name, task.as_ref().map(|(t, _)| t))
    }

    pub(crate) fn repositories(&self, task: &Task) -> Result<Vec<Repository>> {
        self.resolve(None, Some(task))
    }

    pub(crate) fn resolve(
        &self,
        name: Option<&str>,
        task: Option<&Task>,
    ) -> Result<Vec<Repository>> {
        if let Some(key) = name {
            if !self.registered(key) {
                return Err(Error::UnknownRepository(key.into()));
            }
            if let Some(t) = task
                && !t.repositories.iter().any(|k| k == key)
            {
                return Err(crate::RegistrationIssue::NotAssociated {
                    name: key.into(),
                    task: t.id.as_str().into(),
                }
                .into());
            }
        }
        let mut names: Vec<_> = match (name, task) {
            (Some(key), _) => vec![key.to_owned()],
            (_, Some(t)) => t.repositories.clone(),
            _ => self.config.repositories.keys().cloned().collect(),
        };
        if names.is_empty() {
            return Ok(Vec::new());
        }
        let layout = task.and_then(|task| self.layout_warning(task, true));
        names.sort();
        let mut rows = Vec::new();
        for name in names {
            let id = self
                .config
                .repositories
                .get(&name)
                .ok_or_else(|| Error::UnknownRepository(name.clone()))?;
            let task_copy = task.is_some_and(|t| t.task_copies.contains(&name));
            let task_dir = task
                .map(|t| format!("task/{}/repos/{name}", t.id.as_str()))
                .unwrap_or_default();
            let declared = if task_copy {
                task_dir.clone()
            } else {
                format!("repos/{name}")
            };
            let mut row = Repository {
                name,
                id: id.clone(),
                declared,
                task_copy,
                mapped: false,
                path: None,
                warning: layout.clone(),
                status: None,
                expected: None,
            };
            if row.warning.is_none() {
                match self.repository_path(&mut row, &task_dir) {
                    Ok(path) => row.path = Some(path),
                    Err(w) => row.warning = Some(w),
                }
            }
            if self.config.allow(&row.declared).is_err() {
                row.declared.clear();
            }
            rows.push(row);
        }
        Ok(rows)
    }
}
