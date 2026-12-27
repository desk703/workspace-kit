//! Only explicit inventory queries walk a task area. Counts refer to visible
//! entries before filtering. Protected data must never contribute a name or count.
use crate::files::FileType;
use crate::{Error, Result, Status, Task, TaskId, Workspace, lowercase, valid_id};
use std::collections::{HashMap, HashSet};

/// Directory tree to read. The area is independent of [`Status`].
#[derive(Copy, Clone, Debug, Default, Eq, PartialEq)]
pub enum TaskArea {
    /// Cards in `task/`, including completed work that has not been archived.
    #[default]
    Active,
    /// Cards in `archive/`. Restore a card before editing it.
    Archive,
}
impl TaskArea {
    pub(crate) fn directory(self) -> &'static str {
        match self {
            Self::Active => "task",
            Self::Archive => "archive",
        }
    }
    fn opposite(self) -> Self {
        match self {
            Self::Active => Self::Archive,
            Self::Archive => Self::Active,
        }
    }
}

/// All filters are conjunctive. Query matches ID or title, ignoring case.
#[derive(Default, Debug)]
pub struct Filter {
    /// Which tree to scan. Defaults to [`TaskArea::Active`].
    pub area: TaskArea,
    /// Require this direct parent ID.
    pub parent: Option<String>,
    /// Require this exact task kind.
    pub kind: Option<String>,
    /// Case-insensitive substring of the ID and title.
    pub query: Option<String>,
    /// Match the progress recorded on the card.
    pub status: Option<Status>,
    /// Match either the primary domain or a related domain.
    pub domain: Option<String>,
}
impl Filter {
    fn accepts(&self, t: &Task, query: &str) -> bool {
        self.parent
            .as_deref()
            .is_none_or(|p| t.parent_id.as_ref().map(TaskId::as_str) == Some(p))
            && self.kind.as_ref().is_none_or(|k| *k == t.kind)
            && self.status.is_none_or(|s| s == t.status)
            && self
                .domain
                .as_ref()
                .is_none_or(|d| t.domains().any(|name| name == d))
            && (query.is_empty()
                || lowercase(&format!("{} {}", t.id.as_str(), t.title)).contains(query))
    }
}

/// Invalid entries are retained as diagnostics. Their count excludes protected paths.
#[derive(Debug, Default)]
pub struct Inventory {
    /// Visible, valid cards that match all filters.
    pub tasks: Vec<Task>,
    /// Diagnostics from scanning the area, including entries outside the filter.
    pub issues: Vec<Issue>,
    /// Number of visible valid cards before filtering.
    pub valid_count: usize,
    /// Some entries were omitted by policy. No protected names or counts are returned.
    pub protected: bool,
}
impl Inventory {
    /// True if exclusions or diagnostics prevent a complete inventory of the area.
    pub fn incomplete(&self) -> bool {
        self.protected || !self.issues.is_empty()
    }
    /// Number of reported issues, independent of the number of filter matches.
    pub fn invalid_count(&self) -> usize {
        self.issues.len()
    }
}

/// A visible problem found while listing tasks or discovering capabilities.
#[derive(Debug)]
pub enum Issue {
    /// A directory name cannot be used as a portable ID.
    InvalidDirectoryId {
        /// Directory being scanned.
        base: String,
        /// Invalid directory name.
        id: String,
    },
    /// A link was encountered and left untraversed.
    UnexpectedLink {
        /// Directory being scanned.
        base: String,
        /// Workspace-relative path of the link.
        path: String,
    },
    /// An entry could not be inspected.
    Access {
        /// Workspace-relative location of the failure.
        path: String,
        /// Cause returned by the reader.
        error: Error,
    },
    /// A capability refers to a domain that cannot be resolved.
    UnknownDomain(String),
    /// The same ID occurs in both task areas.
    Duplicate {
        /// Shared task ID.
        id: TaskId,
        /// Conflicting directory in the opposite area.
        other: String,
    },
    /// A readable task card contains an invalid reference.
    Reference {
        /// Workspace-relative location of the referring card.
        path: String,
        /// Reason the reference could not be resolved.
        reason: ReferenceIssue,
    },
}

/// A card dependency that could not be validated in the selected workspace.
#[derive(Debug)]
pub enum ReferenceIssue {
    /// An excluded dependency prevents validation. Its name is withheld.
    Protected,
    /// A protected domain. Never retain its name, even for diagnostics.
    ProtectedDomain,
    /// Repository key missing from the workspace registry.
    UnknownRepo(String),
    /// The domain guide could not be verified.
    Domain {
        /// Domain ID from the card.
        domain: String,
        /// Underlying guide error.
        error: Error,
    },
    /// Repeated ID in a chain of task parents.
    Cycle(TaskId),
    /// A parent card is missing or invalid.
    Parent {
        /// Parent ID being resolved.
        id: TaskId,
        /// Underlying parent lookup error.
        error: Error,
    },
}

#[derive(Default)]
pub(crate) struct Scan {
    pub names: Vec<String>,
    pub issues: Vec<Issue>,
    pub protected: bool,
}

impl Workspace {
    /// Inspect one directory level, without traversing links, hidden objects or excluded names.
    pub(crate) fn scan(&self, base: &str) -> Scan {
        let mut scan = Scan::default();
        let dir = match self.directory(base) {
            Ok(dir) => dir,
            Err(Error::Excluded) => {
                scan.protected = true;
                return scan;
            }
            Err(e) if e.missing() => return scan,
            Err(error) => {
                scan.issues.push(Issue::Access {
                    path: base.into(),
                    error,
                });
                return scan;
            }
        };
        let entries = match dir.entries() {
            Ok(entries) => entries,
            Err(error) => {
                scan.issues.push(Issue::Access {
                    path: base.into(),
                    error: error.at(base),
                });
                return scan;
            }
        };
        for entry in entries {
            let Ok(name) = entry.into_string() else {
                scan.issues.push(Issue::Access {
                    path: base.into(),
                    error: Error::UnsafePath.at(base),
                });
                continue;
            };
            if self.config.allow(&name).is_err() {
                scan.protected = true;
                continue;
            }
            if name.starts_with('.') {
                continue;
            }
            match dir.kind(&name) {
                Ok(FileType::Directory) if valid_id(&name) => scan.names.push(name),
                Ok(FileType::Directory) => scan.issues.push(Issue::InvalidDirectoryId {
                    base: base.into(),
                    id: name,
                }),
                Ok(FileType::Symlink) => scan.issues.push(Issue::UnexpectedLink {
                    base: base.into(),
                    path: format!("{base}/{name}"),
                }),
                Ok(_) => (),
                Err(error) => scan.issues.push(Issue::Access {
                    path: base.into(),
                    error: error.at(&format!("{base}/{name}")),
                }),
            }
        }
        scan
    }

    pub(crate) fn check_references(
        &self,
        task: &Task,
        parents: &mut HashMap<TaskId, Option<TaskId>>,
        template: bool,
    ) -> std::result::Result<(), ReferenceIssue> {
        for name in &task.repositories {
            if !self.config.repositories.contains_key(name) {
                return Err(ReferenceIssue::UnknownRepo(name.clone()));
            }
        }
        for domain in task.domains() {
            if let Err(error) = self.directory(&format!("domains/{domain}")) {
                return Err(if matches!(error, Error::Excluded) {
                    ReferenceIssue::ProtectedDomain
                } else {
                    ReferenceIssue::Domain {
                        domain: domain.into(),
                        error,
                    }
                });
            }
        }
        let mut seen = HashSet::new();
        if !template {
            seen.insert(task.id.clone());
        }
        let mut next = task.parent_id.clone();
        while let Some(id) = next {
            if !seen.insert(id.clone()) {
                return Err(ReferenceIssue::Cycle(id));
            }
            if let Some(cached) = parents.get(&id) {
                next = cached.clone();
                continue;
            }
            let parent = match self.card("task", &id) {
                Err(e) if e.missing() => self.card("archive", &id),
                result => result,
            };
            next = match parent {
                Ok((parent, _)) => parent.parent_id,
                Err(Error::Excluded) => return Err(ReferenceIssue::Protected),
                Err(error) => return Err(ReferenceIssue::Parent { id, error }),
            };
            parents.insert(id, next.clone());
        }
        Ok(())
    }

    fn inventory_task(
        &self,
        area: TaskArea,
        id: &TaskId,
        parents: &mut HashMap<TaskId, Option<TaskId>>,
    ) -> std::result::Result<Option<Task>, Issue> {
        let base = area.directory();
        let path = format!("{base}/{}/TASK.md", id.as_str());
        let task = match self.card(base, id) {
            Ok((task, _)) => task,
            Err(Error::Excluded) => return Ok(None),
            Err(error) => return Err(Issue::Access { path, error }),
        };
        let guide = format!("{base}/{}/AGENTS.md", id.as_str());
        match self.guide(&guide) {
            Ok(()) => (),
            Err(Error::Excluded) => return Ok(None),
            Err(error) => return Err(Issue::Access { path: guide, error }),
        }
        let other = format!("{}/{}", area.opposite().directory(), id.as_str());
        match self.directory(&other) {
            Ok(_) => {
                return Err(Issue::Duplicate {
                    id: id.clone(),
                    other,
                });
            }
            Err(e) if e.missing() || matches!(e, Error::Excluded) => (),
            Err(error) => return Err(Issue::Access { path: other, error }),
        }
        match self.check_references(&task, parents, false) {
            Ok(()) => Ok(Some(task)),
            Err(ReferenceIssue::Protected | ReferenceIssue::ProtectedDomain) => Ok(None),
            Err(reason) => Err(Issue::Reference { path, reason }),
        }
    }

    /// Query visible cards. Recheck root identity before each call and keep
    /// parent lookups local to this inventory, even if the handle is reused.
    pub fn inventory(&self, filter: &Filter) -> Result<Inventory> {
        self.checked_config()?;
        let scan = self.scan(filter.area.directory());
        let mut result = Inventory {
            issues: scan.issues,
            protected: scan.protected,
            ..Inventory::default()
        };
        let mut parents = HashMap::new();
        let query = lowercase(filter.query.as_deref().unwrap_or(""));
        for name in scan.names {
            let id = TaskId::new(&name)?;
            match self.inventory_task(filter.area, &id, &mut parents) {
                Ok(Some(task)) => {
                    result.valid_count += 1;
                    if filter.accepts(&task, &query) {
                        result.tasks.push(task);
                    }
                }
                Ok(None) => result.protected = true,
                Err(issue) => result.issues.push(issue),
            }
        }
        Ok(result)
    }
}
