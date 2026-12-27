//! Changes to the shared marker. Never create, move or delete checkout directories.
use crate::{
    Config, Error, Filter, Lock, Result, Task, TaskArea, TaskId, TemplateLanguage, Workspace,
    config::{Link, SHARED, Shared},
    valid_id,
};
use std::{collections::BTreeMap, fmt, path::Path};

/// A rejected change or lookup in the workspace registry.
#[derive(Debug)]
pub enum RegistrationIssue {
    /// The requested key does not satisfy workspace ID rules.
    InvalidKey,
    /// This key is already registered.
    Duplicate(String),
    /// No workspace link uses this key.
    MissingLink(String),
    /// Clear the local override before removing its shared link.
    LocalLink,
    /// A task or template still references the repository.
    InUse {
        /// Repository key proposed for removal.
        name: String,
        /// Workspace-relative location of the reference.
        path: String,
    },
    /// A full scan of the named area was impossible, so removal was refused.
    Incomplete(&'static str),
    /// The active task does not declare the requested repository.
    NotAssociated {
        /// Requested repository key.
        name: String,
        /// Selected task ID.
        task: String,
    },
    /// An explicit active task is required to select a copy.
    TaskRequired,
    /// Checkout resolution failed with a diagnostic and location.
    Unavailable(crate::RepositoryWarning, String),
    /// No check is registered under this name.
    UnknownCheck(String),
    /// The shared marker cannot be replaced.
    ReadOnly,
}

impl fmt::Display for RegistrationIssue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidKey => f.write_str("invalid registration key"),
            Self::Duplicate(name) => write!(f, "registration {name:?} already exists"),
            Self::MissingLink(name) => write!(f, "unknown workspace link {name:?}"),
            Self::LocalLink => f.write_str("remove local link mapping first"),
            Self::InUse { name, path } => write!(
                f,
                "repository {name:?} is used in {path}. Remove that reference first"
            ),
            Self::Incomplete(area) => {
                write!(f, "cannot verify all {area} references before removal")
            }
            Self::NotAssociated { name, task } => {
                write!(f, "repo {name:?} is not associated with {task}")
            }
            Self::TaskRequired => f.write_str("specify an active task with --task"),
            Self::Unavailable(_, _) => f.write_str("checkout unavailable"),
            Self::UnknownCheck(name) => write!(f, "unknown check {name:?}"),
            Self::ReadOnly => f.write_str("cannot replace workspace-kit.json"),
        }
    }
}

impl From<RegistrationIssue> for Error {
    fn from(issue: RegistrationIssue) -> Self {
        Self::Registration(issue)
    }
}

impl Workspace {
    fn edit_shared(
        &mut self,
        key: &str,
        edit: impl Fn(&Self, &mut Shared) -> Result<()>,
    ) -> Result<()> {
        const STAGE: &str = ".wk-config.tmp";
        if !valid_id(key) {
            return Err(RegistrationIssue::InvalidKey.into());
        }
        // Reject invalid edits before touching the filesystem. Repeat the complete
        // inventory under the shared lock just before publishing the result.
        self.checked_config()?;
        self.dir.allow_entry(SHARED, &self.config)?;
        self.config.allow(STAGE)?;
        let original = self.dir.read(SHARED, 64 << 10)?;
        if original.1 & 0o222 == 0 {
            return Err(RegistrationIssue::ReadOnly.into());
        }
        let prepare = || {
            let mut shared = Shared::read(&self.dir)?;
            edit(self, &mut shared)?;
            let data = shared.encode()?;
            Ok::<_, Error>((data, Config::revised(&self.dir, shared)?))
        };
        let (next, config) = prepare()?;
        self.config = self.with_write_lock(|lock| {
            Lock::with(&self.dir, STAGE, |file| {
                file.write(&next, original.1)?;
                self.checked_config()?;
                if prepare()?.0 != next || self.dir.read(SHARED, 64 << 10)? != original {
                    return Err(Error::Conflict);
                }
                lock.check()?;
                file.replace(SHARED)?;
                Ok(config)
            })
        })?;
        Ok(())
    }

    /// Register a direct peer by shared ID. Relative paths start at this workspace.
    pub fn link_workspace(&mut self, key: &str, target: &Path) -> Result<()> {
        self.edit_shared(key, |ws, shared| {
            if ws.config.local.links.contains_key(key) {
                return Err(RegistrationIssue::LocalLink.into());
            }
            if shared.links.contains_key(key) {
                return Err(RegistrationIssue::Duplicate(key.into()).into());
            }
            let target = target
                .to_str()
                .filter(|s| !s.trim().is_empty())
                .ok_or(Error::UnsafePath)?;
            let target = ws.target(target)?;
            let peer = ws.mapped_directory(&target, SHARED)?;
            let id = Config::linked_id(&peer)?;
            let path = relative(&ws.root, &target)?;
            shared.links.insert(key.into(), Link { id, path });
            Ok(())
        })
    }
    /// Remove only the declaration. A local override must be cleared first.
    pub fn unlink_workspace(&mut self, key: &str) -> Result<()> {
        self.edit_shared(key, |ws, shared| {
            if ws.config.local.links.contains_key(key) {
                return Err(RegistrationIssue::LocalLink.into());
            }
            shared
                .links
                .remove(key)
                .ok_or_else(|| RegistrationIssue::MissingLink(key.into()))?;
            Ok(())
        })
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
        let templates = self.scan("templates/task");
        if templates.protected || !templates.issues.is_empty() {
            return Err(RegistrationIssue::Incomplete("template").into());
        }
        for kind in templates.names {
            let source = format!("templates/task/{kind}");
            let t = self
                .template(&kind, TemplateLanguage::English)
                .map_err(|e| e.at(&source))?;
            if t.source != source {
                return Err(Error::Conflict);
            }
            let card = Task::parse(&TaskId::new(&kind)?, &t.card)?;
            if card.repositories.iter().any(|name| name == key) {
                return Err(used(format!("{source}/TASK.md")));
            }
        }
        Ok(())
    }

    /// Borrow the shared map of repository keys to `owner/repository` IDs after revalidating the workspace.
    pub fn registrations(&self) -> Result<&BTreeMap<String, String>> {
        self.checked_config()?;
        Ok(&self.config.repositories)
    }

    /// Descriptions only. No command arguments are exposed by discovery.
    pub fn checks(&self) -> Result<BTreeMap<&str, &str>> {
        self.checked_config()?;
        Ok(self
            .config
            .checks
            .iter()
            .map(|(name, check)| (name.as_str(), check.description.as_str()))
            .collect())
    }
    /// Resolve one explicitly named command. Execution and stream handling belong to the host.
    pub fn check_command(&self, name: &str) -> Result<&[String]> {
        self.checked_config()?;
        self.config
            .checks
            .get(name)
            .map(|c| c.command.as_slice())
            .ok_or_else(|| RegistrationIssue::UnknownCheck(name.into()).into())
    }
}

fn relative(root: &Path, target: &Path) -> Result<String> {
    let (up, base) = root
        .ancestors()
        .enumerate()
        .find(|(_, dir)| target.starts_with(dir))
        .ok_or(Error::UnsafePath)?;
    let mut pieces = vec![".."; up];
    for component in target
        .strip_prefix(base)
        .map_err(|_| Error::UnsafePath)?
        .iter()
    {
        pieces.push(component.to_str().ok_or(Error::UnsafePath)?);
    }
    Ok(pieces.join("/"))
}
