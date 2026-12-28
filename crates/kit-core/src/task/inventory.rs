//! Only explicit inventory queries walk a task area. Counts refer to visible
//! entries before filtering. Protected data must never contribute a name or count.
use crate::Issue;
use crate::{Error, Result, Status, Task, TaskId, Workspace, lowercase};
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

/// A card dependency that could not be validated in the selected workspace.
#[derive(Debug)]
pub enum ReferenceIssue {
    /// An excluded dependency prevents validation. Its name is withheld.
    Protected,
    /// A protected domain. Never retain its name, even for diagnostics.
    ProtectedDomain,
    /// Repository key missing from the workspace registry.
    UnknownRepo(String),
    /// The domain directory could not be verified.
    Domain {
        /// Domain ID from the card.
        domain: String,
        /// Underlying directory access error.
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

impl Workspace {
    pub(crate) fn check_references(
        &self,
        task: &Task,
        parents: &mut HashMap<TaskId, Option<TaskId>>,
    ) -> std::result::Result<(), ReferenceIssue> {
        for name in &task.repositories {
            if !self.registered(name) {
                return Err(ReferenceIssue::UnknownRepo(name.clone()));
            }
        }
        for domain in task.domains() {
            if let Err(error) = self.domain_directory(domain) {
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
        let mut seen = HashSet::from([task.id.clone()]);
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
        match self.check_references(&task, parents) {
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
