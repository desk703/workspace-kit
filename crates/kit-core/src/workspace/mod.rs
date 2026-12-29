//! Pinned workspace identity, discovery and access to shared settings.
mod init;
mod links;
mod tree;
use crate::{CheckIssue, Config, Directory, Error, Lock, Result, Validation, files};
pub(crate) use init::local_patterns;
pub use links::{LinkState, LinkedWorkspace};
use std::path::{Path, PathBuf};
pub use tree::WorkspaceTree;

/// Stable workspace ID. The local root also matters when two clones share this ID.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkspaceId(pub(crate) String);
impl WorkspaceId {
    /// Borrow the ID as stored in the workspace marker.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// A fixed root handle and the caller's initial position. No process-wide current task.
///
/// Show the proposed Markdown to the caller and save only the edit they reviewed.
/// Passing the original revision to both operations catches intervening card edits.
///
/// ~~~no_run
/// use kit_core::{Workspace, TaskId, Change};
/// fn edit_owner(root: &std::path::Path, approve: impl FnOnce(&str) -> bool)
///     -> Result<(), kit_core::Error>
/// {
///     let workspace = Workspace::open(root)?;
///     let id = TaskId::new("first-review")?;
///     let original = workspace.read(&id)?;
///     let edits = Change { owner: Some("Ada".into()), ..Change::default() };
///     let expected = Some(&original.revision);
///     let preview = workspace.preview(&id, &edits, expected)?;
///     if preview.body.as_deref().is_some_and(approve) {
///         let saved = workspace.update(&id, &edits, expected)?;
///         // Keep saved.revision for the next edit. Read again for the full card.
///         assert!(saved.body.is_none());
///     }
///     Ok(())
/// }
/// ~~~
#[derive(Debug)]
pub struct Workspace {
    pub(crate) root: PathBuf,
    pub(crate) dir: Directory,
    pub(crate) config: Config,
    pub(crate) location: String,
    // Pin each directory below the root so replacements cannot reuse an inode.
    pub(crate) origin: Vec<Directory>,
}
pub(crate) const WK_LOCK: &str = ".wk-write.lock";

impl Workspace {
    /// Open exactly this workspace, with no parent search or inferred task.
    /// Supply an absolute path, joining a relative request to the chosen base
    /// first. Both this method and discovery collapse dot segments before
    /// resolving any symlinks, so a cancelled component is never traversed.
    pub fn open(root: &Path) -> Result<Self> {
        let root = files::clean_absolute(root)?.canonicalize()?;
        let dir = Self::open_dir(&root)?;
        let config = Config::load(&dir)?;
        Ok(Self::at_root(root, dir, config))
    }

    fn open_dir(root: &Path) -> Result<Directory> {
        if root.to_str().is_none() {
            return Err(Error::UnsafePath);
        }
        Directory::root(root)
    }

    fn at_root(root: PathBuf, dir: Directory, config: Config) -> Self {
        Self {
            root,
            dir,
            config,
            location: ".".into(),
            origin: Vec::new(),
        }
    }

    /// Locate the nearest marker. A broken marker or nested Git checkout stops discovery.
    /// Later operations verify the root, settings and every directory between the root
    /// and the original location. Rediscover after a conflict before using new data.
    pub fn discover(start: &Path) -> Result<Self> {
        let start = files::clean_absolute(start)?.canonicalize()?;
        for dir in start.ancestors() {
            if files::marker_exists(&dir.join("workspace-kit.json"))? {
                let mut ws = Self::open(dir)?;
                if dir != ws.root {
                    return Err(Error::UnsafePath);
                }
                if dir != start {
                    let loc = start
                        .strip_prefix(dir)
                        .map_err(|_| Error::Outside)?
                        .to_str()
                        .ok_or(Error::UnsafePath)?;
                    #[cfg(windows)]
                    let normalized = loc.replace('\\', "/");
                    #[cfg(windows)]
                    let loc = normalized.as_str();
                    ws.config.allow(loc)?;
                    ws.location = loc.to_owned();
                    for part in loc.split('/') {
                        let parent = ws.origin.last().unwrap_or(&ws.dir);
                        ws.origin.push(parent.discovered_child(part, &ws.config)?);
                    }
                }
                return Ok(ws);
            }
            if files::marker_exists(&dir.join(".git"))? {
                break;
            }
        }
        Err(Error::Outside)
    }

    /// Identity and location accessors report the opening snapshot. They do no I/O.
    pub fn root(&self) -> &Path {
        &self.root
    }
    /// Display name at open time. Use the root and ID to distinguish workspaces.
    pub fn name(&self) -> &str {
        &self.config.name
    }
    /// ID recorded in the marker when the workspace was opened.
    pub fn id(&self) -> &WorkspaceId {
        &self.config.id
    }
    /// Slash-separated discovery path relative to the root, or `.` when opened at the root.
    pub fn location(&self) -> &str {
        &self.location
    }
    pub(crate) fn guide(&self, path: &str) -> Result<()> {
        self.inspect_entry(path, Directory::check_file)
    }

    pub(crate) fn directory(&self, relative: &str) -> Result<Directory> {
        self.dir.checked_child(relative, &self.config)
    }

    pub(crate) fn inspect_entry<T>(
        &self,
        path: &str,
        inspect: impl FnOnce(&Directory, &str) -> Result<T>,
    ) -> Result<T> {
        self.config.allow(path)?;
        let parent;
        let (dir, name) = if let Some((base, name)) = path.rsplit_once('/') {
            parent = self.directory(base)?;
            (&parent, name)
        } else {
            (&self.dir, path)
        };
        dir.allow_entry(name, &self.config)?;
        inspect(dir, name).map_err(|e| e.at(path))
    }

    pub(crate) fn checked_config(&self) -> Result<()> {
        let root = Directory::root(&self.root).map_err(|_| Error::Conflict)?;
        self.dir.same_directory(&root)?;
        if Config::load(&self.dir)? != self.config {
            return Err(Error::Conflict);
        }
        // A nearer workspace or Git boundary invalidates the original discovery,
        // even if every file at the old root still has the same contents.
        let mut parent = root;
        for (part, original) in self.location.split('/').zip(&self.origin) {
            let child = parent
                .discovered_child(part, &self.config)
                .map_err(|_| Error::Conflict)?;
            original.same_directory(&child)?;
            parent = child;
        }
        Ok(())
    }

    pub(crate) fn with_write_lock<T>(&self, op: impl FnOnce(&Lock<'_>) -> Result<T>) -> Result<T> {
        self.checked_config()?;
        self.config.allow(WK_LOCK)?;
        Lock::with(&self.dir, WK_LOCK, |lock| {
            self.checked_config()?;
            op(lock)
        })
    }

    pub(crate) fn check_workspace(&self, report: &mut Validation) {
        self.check_guide(report, "AGENTS.md", CheckIssue::Structure);
        self.optional_directories(report, "", &["local", "todo"], CheckIssue::Structure);
    }
}
