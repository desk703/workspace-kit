//! Portable task versions. Only explicit snapshots inspect Git. Handoffs and
//! validation read the file without opening any checkout.
use super::{Revision, Task, TaskEditor, TaskId};
use crate::{Directory, Error, Lock, RegistrationIssue, Result, Workspace, config, valid_id};
use serde::{Deserialize, Deserializer, Serialize, de};
use std::{collections::BTreeMap, fmt};

const FILE: &str = "versions.json";
const LIMIT: usize = 64 << 10;

/// A registered repository and the exact commits to recover across machines.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RepositoryVersion {
    /// Registered owner/repository, independent of this machine's path.
    pub id: String,
    /// First recorded commit for this key and identity.
    pub base: String,
    /// Commit at the last successful snapshot.
    pub commit: String,
    /// A discovery hint only. Detached HEAD has no branch.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "branch"
    )]
    pub branch: Option<String>,
}

fn branch<'de, D: Deserializer<'de>>(d: D) -> std::result::Result<Option<String>, D::Error> {
    String::deserialize(d).map(Some)
}

/// The complete contents of a task's optional versions.json.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Versions {
    /// File format version, independent of the CLI envelope.
    pub schema_version: u8,
    /// Registered keys, sorted for stable diffs.
    #[serde(deserialize_with = "unique_repositories")]
    pub repositories: BTreeMap<String, RepositoryVersion>,
}

// A plain BTreeMap silently accepts the last of two conflicting versions.
fn unique_repositories<'de, D: Deserializer<'de>>(
    d: D,
) -> std::result::Result<BTreeMap<String, RepositoryVersion>, D::Error> {
    struct Repositories;
    impl<'de> de::Visitor<'de> for Repositories {
        type Value = BTreeMap<String, RepositoryVersion>;
        fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.write_str("unique repository keys")
        }
        fn visit_map<A: de::MapAccess<'de>>(
            self,
            mut map: A,
        ) -> std::result::Result<Self::Value, A::Error> {
            let mut entries = BTreeMap::new();
            while let Some((name, version)) = map.next_entry()? {
                if entries.insert(name, version).is_some() {
                    return Err(de::Error::custom("duplicate repository"));
                }
            }
            Ok(entries)
        }
    }
    d.deserialize_map(Repositories)
}

/// Successful preview or publication. The card itself is never changed.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    /// Workspace-relative file name.
    pub path: String,
    /// Source TASK.md revision.
    pub revision: Revision,
    /// True when no write was requested.
    pub dry_run: bool,
    /// Portable file contents.
    pub versions: Versions,
}

/// A rejected version record or snapshot request.
#[derive(Debug)]
pub enum VersionIssue {
    Invalid,
    Stale,
    Empty,
    Modified(String),
    NoCommit(String),
    ReadOnly,
}

impl VersionIssue {
    pub fn message(&self, zh: bool) -> String {
        match (self, zh) {
            (Self::Invalid, false) => "Expected a valid versions.json v1 file up to 64 KiB with full Git commit IDs".into(),
            (Self::Invalid, true) => "versions.json 需符合 v1 格式，不超过 64 KiB 并使用完整 Git 提交 ID".into(),
            (Self::Stale, false) => "versions.json disagrees with the task or registry. Review and preview a new snapshot".into(),
            (Self::Stale, true) => "versions.json 与任务或登记不一致，请核对并预览新快照".into(),
            (Self::Empty, false) => "This task has no repositories to record".into(),
            (Self::Empty, true) => "此任务没有可记录的仓库".into(),
            (Self::Modified(key), false) => format!("{key} has uncommitted changes. Review them before taking a snapshot"),
            (Self::Modified(key), true) => format!("{key} 有未提交的改动，请核对后再记录版本"),
            (Self::NoCommit(key), false) => format!("{key} has no valid HEAD commit"),
            (Self::NoCommit(key), true) => format!("{key} 缺少有效的 HEAD 提交"),
            (Self::ReadOnly, false) => "versions.json is read-only".into(),
            (Self::ReadOnly, true) => "versions.json 为只读文件".into(),
        }
    }
}

fn oid(s: &str) -> bool {
    matches!(s.len(), 40 | 64)
        && s.bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
        && s.bytes().any(|b| b != b'0')
}

fn invalid() -> Error {
    Error::Versions(VersionIssue::Invalid)
}

impl Versions {
    fn validate(&self) -> Result<()> {
        if self.schema_version != 1
            || self.repositories.is_empty()
            || !self.repositories.iter().all(|(key, v)| {
                valid_id(key)
                    && config::repository(&v.id)
                    && oid(&v.base)
                    && oid(&v.commit)
                    && v.base.len() == v.commit.len()
                    && v.branch.as_ref().is_none_or(|s| {
                        !s.is_empty()
                            && !s.starts_with('/')
                            && !s.contains([':', '\\', ' '])
                            && !s.contains(char::is_control)
                    })
            })
        {
            return Err(invalid());
        }
        Ok(())
    }

    fn parse(text: &str) -> Result<Self> {
        // Serde also accepts positional arrays for structs. Only named JSON
        // objects are portable records. Parse the original bytes for duplicates.
        let shape: serde_json::Value = serde_json::from_str(text).map_err(|_| invalid())?;
        if !shape
            .get("repositories")
            .and_then(|r| r.as_object())
            .is_some_and(|repos| repos.values().all(|entry| entry.is_object()))
        {
            return Err(invalid());
        }
        let versions: Self = serde_json::from_str(text).map_err(|_| invalid())?;
        versions.validate()?;
        Ok(versions)
    }
}

impl Workspace {
    fn version_file(&self, parent: &Directory) -> Result<Option<(String, u32)>> {
        parent.allow_entry(FILE, &self.config)?;
        if parent.lookup(FILE)?.is_none() {
            return Ok(None);
        }
        parent.check_file(FILE)?;
        parent.read(FILE, LIMIT).map(Some).map_err(|e| match e {
            Error::TooLarge | Error::InvalidEncoding => invalid(),
            other => other,
        })
    }

    /// Read the optional version record for a previously read task, without Git.
    pub fn versions_for(&self, task: &Task) -> Result<Option<Versions>> {
        self.checked_config()?;
        self.read_versions(task)
    }

    // Inventory validation already pins and rechecks the workspace as a whole.
    pub(crate) fn read_versions(&self, task: &Task) -> Result<Option<Versions>> {
        let area = if task.archived { "archive" } else { "task" };
        let dir = self.directory(&format!("{area}/{}", task.id.as_str()))?;
        let Some((text, _)) = self.version_file(&dir)? else {
            return Ok(None);
        };
        let versions = Versions::parse(&text)?;
        if versions.repositories.len() != task.repositories.len()
            || !task.repositories.iter().all(|key| {
                versions
                    .repositories
                    .get(key)
                    .is_some_and(|v| self.config.repositories.get(key) == Some(&v.id))
            })
        {
            return Err(Error::Versions(VersionIssue::Stale));
        }
        Ok(Some(versions))
    }

    fn capture(&self, task: &Task, previous: Option<&Versions>) -> Result<Versions> {
        if task.repositories.is_empty() {
            return Err(Error::Versions(VersionIssue::Empty));
        }
        let mut rows = self.repositories(task)?;
        self.inspect_rows(&mut rows, true);
        let mut repositories = BTreeMap::new();
        for row in rows {
            if let Some(reason) = row.warning {
                return Err(RegistrationIssue::Unavailable(reason, row.declared).into());
            }
            let head = row.status.ok_or(Error::Conflict)?;
            if head.modified {
                return Err(Error::Versions(VersionIssue::Modified(row.name)));
            }
            if !oid(&head.commit) {
                return Err(Error::Versions(VersionIssue::NoCommit(row.name)));
            }
            let base = previous
                .and_then(|p| p.repositories.get(&row.name))
                .filter(|v| v.id == row.id)
                .map_or_else(|| head.commit.clone(), |v| v.base.clone());
            repositories.insert(
                row.name,
                RepositoryVersion {
                    id: row.id,
                    base,
                    commit: head.commit,
                    branch: (head.branch != "(detached)").then_some(head.branch),
                },
            );
        }
        let versions = Versions {
            schema_version: 1,
            repositories,
        };
        versions.validate()?;
        Ok(versions)
    }
}

impl TaskEditor<'_> {
    /// Inspect the active task's local checkouts. A preview takes no locks.
    /// A write publishes the entire record or leaves the previous file intact.
    pub fn snapshot(
        &self,
        id: &TaskId,
        expected: Option<&Revision>,
        dry_run: bool,
    ) -> Result<Snapshot> {
        if dry_run {
            return self.record(id, expected, None);
        }
        self.0
            .with_write_lock(|lock| self.record(id, expected, Some(lock)))
    }

    fn record(
        &self,
        id: &TaskId,
        expected: Option<&Revision>,
        lock: Option<&Lock<'_>>,
    ) -> Result<Snapshot> {
        let ws = self.0;
        let parent = ws.update_dir(id)?;
        let detail = ws.read(id)?;
        if expected.is_some_and(|rev| rev != &detail.revision) {
            return Err(Error::Conflict);
        }
        ws.validate_references(&detail.task)?;
        let path = format!("task/{}/{FILE}", id.as_str());
        let original = ws.version_file(&parent).map_err(|e| e.at(&path))?;
        let mode = original.as_ref().map_or(0o644, |(_, mode)| *mode);
        if mode & 0o222 == 0 {
            return Err(Error::Versions(VersionIssue::ReadOnly));
        }
        let previous = original
            .as_ref()
            .map(|(text, _)| Versions::parse(text))
            .transpose()?;
        let versions = ws.capture(&detail.task, previous.as_ref())?;
        let text = serde_json::to_string_pretty(&versions).map_err(|_| invalid())? + "\n";
        if text.len() > LIMIT {
            return Err(invalid());
        }
        if let Some(lock) = lock {
            Lock::with(&parent, super::TASK_LOCK, |stage| {
                stage.write(&text, mode)?;
                if ws.capture(&detail.task, previous.as_ref())? != versions {
                    return Err(Error::Conflict);
                }
                ws.checked_config()?;
                parent.same_directory(&ws.update_dir(id)?)?;
                if ws.read(id)?.revision != detail.revision || ws.version_file(&parent)? != original
                {
                    return Err(Error::Conflict);
                }
                lock.check()?;
                if original.is_some() {
                    stage.replace(FILE)
                } else {
                    stage.install_new(FILE)
                }
            })?;
        }
        Ok(Snapshot {
            path,
            revision: detail.revision,
            dry_run: lock.is_none(),
            versions,
        })
    }
}
