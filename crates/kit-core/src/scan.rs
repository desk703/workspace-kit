//! One-level enumeration with no traversal of protected paths.
use crate::{Error, ReferenceIssue, TaskId, Workspace, files::FileType, valid_id};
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
    /// Visible skill entry whose ID collides with another after Unicode normalization.
    AmbiguousSkill(String),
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

#[derive(Default)]
pub(crate) struct Scan {
    pub names: Vec<String>,
    pub issues: Vec<Issue>,
    pub protected: bool,
}

impl Workspace {
    /// Inspect one directory level, without traversing links, hidden objects or excluded names.
    pub(crate) fn scan(&self, base: &str) -> Scan {
        self.scan_by(base, valid_id)
    }
    pub(crate) fn scan_by(&self, base: &str, accept: fn(&str) -> bool) -> Scan {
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
                Ok(FileType::Directory) if accept(&name) => scan.names.push(name),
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
}
