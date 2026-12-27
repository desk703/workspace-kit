use crate::ReferenceIssue;
use std::{fmt, io};

/// A problem reading the shared marker or local settings.
#[derive(Debug)]
pub enum ConfigIssue {
    /// The settings path does not point to a regular file.
    NotFile,
    /// The settings file exceeds 64 KiB.
    TooLarge,
    /// The settings are not UTF-8.
    InvalidEncoding,
    /// The JSON parser rejected the document.
    Syntax(String),
    /// More data followed the JSON value.
    TrailingData,
    /// The given field is not part of the settings schema.
    UnknownField(String),
    /// An exclusion must be a valid name pattern without path separators.
    Pattern,
    /// A repository declaration contains an invalid key or identity.
    Repository {
        /// Declared short name.
        key: String,
        /// Declared `owner/repository` identity.
        id: String,
    },
    /// Invalid shared link declaration for the given key.
    Link(String),
    /// Invalid command registration for the given key.
    Check(String),
    /// Invalid local workspace path override.
    LocalLink(String),
    /// Invalid local repository path override.
    LocalRepository(String),
}

impl fmt::Display for ConfigIssue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotFile => f.write_str("expected regular file"),
            Self::TooLarge => f.write_str("file exceeds 64 KiB"),
            Self::InvalidEncoding => f.write_str("expected UTF-8 JSON"),
            Self::Syntax(message) => f.write_str(message),
            Self::TrailingData => f.write_str("unexpected trailing data"),
            Self::UnknownField(key) => write!(f, "json: unknown field {key:?}"),
            Self::Pattern => {
                f.write_str("exclude requires valid name patterns without path separators")
            }
            Self::Repository { key, id } => write!(f, "invalid repository {key:?} ({id})"),
            Self::Link(key) => write!(f, "invalid workspace link {key:?}"),
            Self::Check(key) => write!(f, "invalid check {key:?}"),
            Self::LocalLink(key) => write!(f, "invalid local link {key:?}"),
            Self::LocalRepository(key) => write!(f, "invalid local repository {key:?}"),
        }
    }
}

/// Template errors carry the offending name or limit for UI diagnostics.
#[derive(Debug)]
pub enum TemplateIssue {
    /// A template directory has an invalid ID.
    DirectoryId(String),
    /// A link was found in the template tree.
    Link(String),
    /// The requested template key is invalid.
    Kind(String),
    /// No visible template has this key.
    Unknown(String),
    /// The card kind must match its template directory.
    Mismatch(String),
    /// The initial status must be planned.
    Planned(String),
    /// The template exceeds 512 entries.
    EntryLimit,
    /// Unsupported filesystem entry in the template tree.
    Entry(String),
    /// A template file exceeds 64 KiB.
    Size,
    /// A template file is not UTF-8.
    Encoding,
    /// All template files together exceed 4 MiB.
    Total,
    /// Invalid directory in the proposed layout.
    Directory(String),
    /// A required task directory would be occupied by another entry.
    ExpectedDirectory(String),
    /// A template attempts to place a file inside a checkout.
    CheckoutFile(String),
    /// A file and a directory have the same output path.
    Collision(String),
    /// Two spellings could resolve to the same destination.
    Alias(String),
    /// A proposed checkout directory is inconsistent with the declared task copies.
    CheckoutDirectory(String),
}

impl fmt::Display for TemplateIssue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::DirectoryId(id) => write!(f, "invalid directory ID {id:?}"),
            Self::Link(path) => write!(f, "unexpected link {path}"),
            Self::Kind(kind) => write!(f, "invalid template ID {kind:?}"),
            Self::Unknown(kind) => write!(f, "unknown kind {kind:?}. Run wk task templates"),
            Self::Mismatch(kind) => write!(f, "template kind must match directory {kind:?}"),
            Self::Planned(kind) => write!(f, "template {kind:?} must start planned"),
            Self::EntryLimit => f.write_str("template exceeds 512 entries"),
            Self::Entry(path) => write!(f, "unsupported template entry {path:?}"),
            Self::Size => f.write_str("file exceeds 64 KiB"),
            Self::Encoding => f.write_str("expected UTF-8"),
            Self::Total => f.write_str("template exceeds 4 MiB"),
            Self::Directory(path) => write!(f, "invalid directory {path:?}"),
            Self::ExpectedDirectory(path) => write!(f, "expected a task directory at {path}"),
            Self::CheckoutFile(path) => write!(f, "unexpected checkout file at {path}"),
            Self::Alias(path) => write!(f, "ambiguous template output name at {path}"),
            Self::Collision(path) => write!(f, "file and directory collide at {path}"),
            Self::CheckoutDirectory(path) => write!(
                f,
                "unexpected checkout directory at {path}. Check Task Copies"
            ),
        }
    }
}

/// Distinguish conditions the caller may resolve from invalid or unsupported data.
#[derive(Debug)]
pub enum Error {
    /// Discovery reached a boundary without finding a usable workspace.
    Outside,
    /// A registry operation failed. Inspect the enclosed reason before retrying.
    Registration(crate::RegistrationIssue),
    /// The marker does not identify a valid v2 workspace.
    InvalidConfig,
    /// A workspace marker is present or cannot safely be ruled out.
    AlreadyInitialized,
    /// The destination changed during initialization. Inspect it before retrying.
    InitChanged,
    /// Initialization could not release its lock.
    InitCleanup {
        /// Whether the marker was published before cleanup failed.
        published: bool,
    },
    /// Initialization published the marker but a later operation failed. Reopen the workspace.
    Initialized(Box<Error>),
    /// Shared or local settings could not be loaded.
    Config(ConfigIssue),
    /// A card is missing required metadata or cannot be parsed.
    InvalidCard,
    /// Invalid card header with a diagnostic for the offending field.
    Header(String),
    /// The input or proposed output exceeds the permitted size.
    TooLarge,
    /// The file cannot be read as UTF-8.
    InvalidEncoding,
    /// The operation requires a directory at this location.
    NotDirectory,
    /// The operation requires a regular file at this location.
    NotFile,
    /// An operation failed at a known path. Inspect the nested error for its cause.
    At {
        /// Location of the failed operation.
        path: String,
        /// Underlying typed failure.
        source: Box<Error>,
    },
    /// The supplied progress value is not a recognized status.
    InvalidStatus(String),
    /// The shared registry has no repository with this key.
    UnknownRepository(String),
    /// The supplied ID fails the portable naming rules.
    InvalidId,
    /// The requested fields cannot be used for this operation.
    InvalidChange,
    /// An edit would leave an invalid card reference.
    Reference(Box<ReferenceIssue>),
    /// The chosen template is invalid or cannot be applied.
    Template(TemplateIssue),
    /// An update needs at least one field.
    NoChanges,
    /// The named single-line field contains a control character.
    Multiline(&'static str),
    /// The destination already exists and was left in place.
    Occupied(String),
    /// Release task-local copies before moving this task.
    CopiesInUse(String),
    /// A checkout or nested workspace prevents moving the task directory.
    NestedCheckout,
    /// Possible Git administrative data must be checked before a move.
    GitData(String),
    /// The task directory contains a link or special file that prevents a safe move.
    UnsafeMove,
    /// Staging data could not be removed safely. Inspect the workspace before retrying.
    StagingCleanup,
    /// Workspace policy excludes the requested entry.
    Excluded,
    /// The path does not meet the operation's directory and link requirements.
    UnsafePath,
    /// The expected revision or workspace snapshot is stale. Refresh before resubmitting the edit.
    Conflict,
    /// The named lock is unavailable. Check for an active writer.
    Busy(&'static str),
    /// The task card is not writable.
    ReadOnly,
    /// Discovery did not select an active task. Supply an explicit ID.
    NoTask,
    /// An underlying filesystem or operating system operation failed.
    Io(io::Error),
    /// A lock could not be safely removed. Check the card before retrying.
    Cleanup(&'static str),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Outside => "outside a workspace. Use wk workspace init to start one",
            Self::Registration(issue)=>return issue.fmt(f),
            Self::InvalidConfig => "expected schemaVersion 2, id and name",
            Self::AlreadyInitialized => "workspace-kit.json already exists or is inaccessible",
            Self::InitChanged => "workspace changed during initialization. Check the directory and retry",
            Self::InitCleanup { published: true } => "Workspace initialized. Could not release .wk-write.lock. Reopen the workspace and verify the lock before proceeding",
            Self::InitCleanup { published: false } => "Initialization failed. Could not release .wk-write.lock. Inspect the directory and lock before retrying",
            Self::Initialized(source) => return write!(f, "Workspace initialized. Reopen it before proceeding. {source}"),
            Self::Config(issue) => return issue.fmt(f),
            Self::InvalidCard => "expected title, status and kind",
            Self::Header(message) => message,
            Self::TooLarge | Self::InvalidEncoding => "expected UTF-8 within 16 MiB",
            Self::NotDirectory => "expected a directory, not a link or file",
            Self::NotFile => "expected a regular file",
            Self::InvalidStatus(value) => return write!(f, "invalid status {value:?}"),
            Self::UnknownRepository(key) => return write!(f, "unknown repository {key:?}"),
            Self::At { path, source } => {
                return match source.as_ref() {
                    Self::Io(e) if e.kind() == io::ErrorKind::NotFound => {
                        write!(f, "statat {path}: no such file or directory")
                    }
                    Self::Io(e) if e.kind() == io::ErrorKind::PermissionDenied => {
                        write!(f, "openat {path}: permission denied")
                    }
                    _ => write!(f, "{path}: {source}"),
                };
            }
            Self::InvalidId => "invalid ID",
            Self::InvalidChange => "expected a valid status or single-line changes",
            Self::Reference(reason) => return reason.fmt(f),
            Self::Template(issue) => return issue.fmt(f),
            Self::NoChanges => "no changes supplied",
            Self::Multiline(field) => return write!(f, "{field} must be single line"),
            Self::Occupied(path) => return write!(f, "destination occupied: {path}"),
            Self::CopiesInUse(id) => return write!(f, "release required Task Copies before moving {id}"),
            Self::NestedCheckout => "relocate checkouts or nested workspaces before moving task",
            Self::GitData(path) => return write!(f, "possible Git administrative directory at {path}. Verify and relocate dependent worktrees and Git data before moving the task"),
            Self::UnsafeMove => "cannot safely move links or special files",
            Self::StagingCleanup => "could not safely remove staging data. Inspect the workspace before retrying",
            Self::Excluded => "path excluded by workspace policy",
            Self::UnsafePath => "expected a regular file and real directories without links",
            Self::Conflict => "stale revision; read the task again",
            Self::Busy(name) => return write!(f, "cannot lock {name}: check for an active writer"),
            Self::ReadOnly => "card is not a writable regular file",
            Self::NoTask => "no current task. Specify ID",
            Self::Io(error) => return error.fmt(f),
            Self::Cleanup(name) => {
                return write!(
                    f,
                    "could not release {name}; verify the card and lock before retrying"
                );
            }
        })
    }
}
impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::At { source, .. } | Self::Initialized(source) => Some(source),
            Self::Io(e) => Some(e),
            _ => None,
        }
    }
}
impl From<io::Error> for Error {
    fn from(e: io::Error) -> Self {
        Self::Io(e)
    }
}
#[cfg(unix)]
impl From<rustix::io::Errno> for Error {
    fn from(e: rustix::io::Errno) -> Self {
        Self::Io(e.into())
    }
}
impl Error {
    pub(crate) fn at(self, path: &str) -> Self {
        Self::At {
            path: path.to_owned(),
            source: Box::new(self),
        }
    }
    pub(crate) fn missing(&self) -> bool {
        match self {
            Self::At { source, .. } => source.missing(),
            Self::Io(e) => e.kind() == io::ErrorKind::NotFound,
            _ => false,
        }
    }
}

impl fmt::Display for ReferenceIssue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Protected => Error::Excluded.fmt(f),
            Self::ProtectedDomain => write!(f, "domain: {}", Error::Excluded),
            Self::UnknownRepo(name) => write!(f, "unknown repo {name:?}"),
            Self::Domain { domain, error } => write!(f, "domain {domain}: {error}"),
            Self::Cycle(id) => write!(f, "parent cycle at {}", id.as_str()),
            Self::Parent { id, error } => {
                write!(f, "missing or invalid parent {:?}: {error}", id.as_str())
            }
        }
    }
}
