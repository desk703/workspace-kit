//! Changes to the shared marker. Never create, move or delete checkout directories.
use crate::{
    Config, Error, Lock, Result, Workspace,
    config::{SHARED, Shared},
    valid_id,
};
use std::{collections::BTreeMap, fmt};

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
    /// A task still references the repository.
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
    pub(crate) fn edit_shared(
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
