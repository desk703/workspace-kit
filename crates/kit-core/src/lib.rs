//! Offline discovery, queries and task lifecycle operations for local v2 workspaces.
//!
//! A host can use this crate without invoking the CLI or changing the process directory.
//! Pass an absolute path to [`Workspace::open`] for a known root or [`Workspace::discover`]
//! for a directory inside a workspace. Keep the root, workspace ID, task ID and revision
//! together. Two clones may have identical IDs and contents.
//!
//! Use [`Workspace::view`] for startup, [`Workspace::inventory`] for task lists and
//! [`Workspace::find`] for guides. Check [`Inventory::incomplete`] and [`Search::issues`]
//! before treating an empty result as conclusive. These calls do not run Git or external checks.
//!
//! For edits, see the [`Workspace`] example. On [`Error::Conflict`], refresh the workspace
//! and the card before proposing the edit again. After [`Error::Cleanup`] a write may
//! already have succeeded. Inspect the card and lock before retrying.
#![cfg_attr(not(windows), forbid(unsafe_code))]
#![cfg_attr(windows, deny(unsafe_code))]

mod card;
mod config;
mod error;
mod files;
mod git;
mod init;
mod inventory;
mod lifecycle;
mod mappings;
mod registration;
pub use registration::RegistrationIssue;
mod summary;
mod templates;
mod validation;
mod view;

use std::path::{Path, PathBuf};

pub use card::{Change, Revision, Status, Task, TaskId};
use config::Config;
pub use error::{ConfigIssue, Error, TemplateIssue};
use files::{Directory, ExclusiveFile as Lock};
pub use inventory::{Filter, Inventory, Issue, ReferenceIssue, TaskArea};
pub use lifecycle::TaskEditor;
pub use mappings::{GitStatus, LinkState, LinkedWorkspace, Repository, RepositoryWarning};
pub use summary::{Summary, Warning};
pub use templates::{Template, TemplateLanguage};
pub use validation::{CheckIssue, Finding, Validation};
pub use view::{Capability, CapabilityKind, Search, View};

type Result<T> = std::result::Result<T, Error>;

// Match the v2 search contract's one-code-point, locale-independent lowercasing.
fn lowercase(text: &str) -> String {
    text.chars()
        .map(|c| c.to_lowercase().next().unwrap_or(c))
        .collect()
}

fn valid_id(s: &str) -> bool {
    (1..=80).contains(&s.len())
        && s.bytes().enumerate().all(|(i, c)| {
            c.is_ascii_lowercase() || c.is_ascii_digit() || (i > 0 && matches!(c, b'_' | b'-'))
        })
}

/// Stable workspace ID. The local root also matters when two clones share this ID.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkspaceId(String);
impl WorkspaceId {
    /// Borrow the ID as stored in the workspace marker.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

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
    root: PathBuf,
    dir: Directory,
    config: Config,
    location: String,
    // Pin each directory below the root so replacements cannot reuse an inode.
    origin: Vec<Directory>,
}
const WK_LOCK: &str = ".wk-write.lock";
const TASK_LOCK: &str = ".wk-update.lock";
const CARD_LIMIT: usize = 16 << 20;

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
    /// Infer an active-area ID from the discovery path after checking the workspace.
    /// Returns [`Error::NoTask`] outside `task/<id>`. Call [`Self::read`] to load the card.
    pub fn current_task(&self) -> Result<TaskId> {
        self.checked_config()?;
        self.task_at_location()
    }

    fn task_at_location(&self) -> Result<TaskId> {
        let mut parts = self.location.split('/');
        if parts.next() != Some("task") {
            return Err(Error::NoTask);
        }
        TaskId::new(parts.next().ok_or(Error::NoTask)?)
    }

    fn directory(&self, relative: &str) -> Result<Directory> {
        self.dir.checked_child(relative, &self.config)
    }

    fn inspect_entry<T>(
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

    fn card(&self, area: &str, id: &TaskId) -> Result<(Task, String)> {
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

    fn read_at(&self, area: &str, id: &TaskId) -> Result<Detail> {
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

    fn checked_config(&self) -> Result<()> {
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
        self.validate_references(&task, false)?;
        Ok(Detail {
            task,
            revision,
            body: Some(new_body),
        })
    }

    fn validate_references(&self, task: &Task, template: bool) -> Result<()> {
        self.check_references(task, &mut Default::default(), template)
            .map_err(|problem| match problem {
                ReferenceIssue::Protected => Error::Excluded,
                other => Error::Reference(Box::new(other)),
            })
    }

    fn update_dir(&self, id: &TaskId) -> Result<Directory> {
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

    fn with_write_lock<T>(&self, op: impl FnOnce(&Lock<'_>) -> Result<T>) -> Result<T> {
        self.checked_config()?;
        self.config.allow(WK_LOCK)?;
        Lock::with(&self.dir, WK_LOCK, |lock| {
            self.checked_config()?;
            op(lock)
        })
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
                self.validate_references(&detail.task, false)?;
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
}

#[cfg(test)]
mod tests {
    #[cfg(target_os = "linux")]
    mod access;
    mod init;
    mod lifecycle;
    mod reads;
    mod registration;
    mod validation;

    use super::*;
    use std::{
        fs, io,
        sync::{
            Barrier,
            atomic::{AtomicU64, Ordering},
        },
    };

    #[path = "../../../tests/fs.rs"]
    mod fixtures;
    use fixtures::symlink;
    #[cfg(unix)]
    use std::os::unix::fs::PermissionsExt;

    fn read_only(path: &Path, mode: u32) {
        #[cfg(unix)]
        let permissions = fs::Permissions::from_mode(mode);
        #[cfg(windows)]
        let permissions = {
            assert_eq!(mode & 0o222, 0);
            let mut permissions = path.metadata().unwrap().permissions();
            permissions.set_readonly(true);
            permissions
        };
        fs::set_permissions(path, permissions).unwrap();
    }
    const CONFIG: &str = r#"{"schemaVersion":2,"id":"studio","name":"Studio"}"#;
    const CARD: &str = "# Draft\n- Kind: article\n- Status: review\n- Owner: Kim\n## Goal\nCheck figures.\n## Scope and authorization\nReview only.\n";
    const TASK: &str = "task/draft/TASK.md";
    struct Sandbox(PathBuf);
    impl Sandbox {
        fn new() -> Self {
            static NEXT: AtomicU64 = AtomicU64::new(0);
            let base = std::env::temp_dir().canonicalize().unwrap();
            let root = loop {
                let index = NEXT.fetch_add(1, Ordering::Relaxed);
                let path = base.join(format!("wk-test-{}-{index}", std::process::id()));
                match fixtures::private_directory(&path) {
                    Ok(()) => break path,
                    Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
                    Err(e) => panic!("cannot create temporary test directory: {e}"),
                }
            };
            let sandbox = Self(root);
            sandbox.init("studio");
            sandbox
        }
        fn init(&self, name: &str) {
            let root = self.0.join(name);
            fs::create_dir_all(root.join("task/draft/docs")).unwrap();
            fs::create_dir(root.join("context")).unwrap();
            for (path, text) in [
                ("workspace-kit.json", CONFIG),
                ("AGENTS.md", "Rules"),
                ("task/draft/AGENTS.md", "Guide"),
                (TASK, CARD),
            ] {
                fs::write(root.join(path), text).unwrap();
            }
        }
        fn root(&self) -> PathBuf {
            self.0.join("studio")
        }
        fn task(&self) -> PathBuf {
            self.root().join(TASK)
        }
        fn open(&self) -> Workspace {
            Workspace::discover(&self.root().join("task/draft/docs")).unwrap()
        }
        fn snapshot(&self) -> Vec<(PathBuf, u32, Vec<u8>)> {
            fn collect(path: &Path, out: &mut Vec<(PathBuf, u32, Vec<u8>)>) {
                let meta = path.symlink_metadata().unwrap();
                let data = if meta.is_dir() {
                    for child in fs::read_dir(path).unwrap() {
                        collect(&child.unwrap().path(), out);
                    }
                    Vec::new()
                } else if meta.is_symlink() {
                    fs::read_link(path)
                        .unwrap()
                        .as_os_str()
                        .as_encoded_bytes()
                        .to_owned()
                } else {
                    fs::read(path).unwrap()
                };
                out.push((path.to_owned(), fixtures::mode(&meta), data));
            }
            let mut result = Vec::new();
            collect(&self.0, &mut result);
            result.sort();
            result
        }
    }
    impl Drop for Sandbox {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }
    fn owner(name: &str) -> Change {
        Change {
            owner: Some(name.into()),
            ..Change::default()
        }
    }
    fn id() -> TaskId {
        TaskId::new("draft").unwrap()
    }

    #[test]
    fn open_handle_rechecks_policy_and_root_for_reads_and_writes() {
        let s = Sandbox::new();
        let ws = s.open();
        let old = ws.read(&id()).unwrap().revision;
        let reject = || {
            let before = s.snapshot();
            assert!(ws.read(&id()).is_err());
            assert!(ws.view().is_err());
            assert!(ws.current_task().is_err());
            assert!(ws.preview(&id(), &owner("Other"), Some(&old)).is_err());
            assert!(ws.update(&id(), &owner("Other"), Some(&old)).is_err());
            assert_eq!(before, s.snapshot());
        };
        let local = s.root().join("workspace-kit.local.json");
        fs::write(&local, r#"{"exclude":["TASK.md"]}"#).unwrap();
        reject();
        assert!(matches!(s.open().read(&id()), Err(Error::Excluded)));
        fs::remove_file(local).unwrap();
        assert!(ws.view().is_ok());
        fs::rename(s.root(), s.0.join("moved")).unwrap();
        s.init("studio");
        assert_eq!(s.open().read(&id()).unwrap().revision, old);
        reject();
    }

    #[test]
    fn preview_and_commit_preserve_bytes_mode_and_clone_isolation() {
        let s = Sandbox::new();
        s.init("other");
        let original = "\u{feff}# Draft\r\n- 类型：article\r\n<!--\r\n- 负责人：fake\r\n## Test\r\n-->\r\n- 当前状态：待评审\r\n- x: memo\r\n## 目标\r\n- Owner: never edit";
        let wanted = "\u{feff}# Draft\r\n- 类型：article\r\n<!--\r\n- 负责人：fake\r\n## Test\r\n-->\r\n- 当前状态：进行中\r\n- x: memo\r\n- next: 核对\r\n- owner: Lin\r\n## 目标\r\n- Owner: never edit";
        let other = s.0.join("other").join(TASK);
        for path in [&s.task(), &other] {
            fs::write(path, original).unwrap();
            #[cfg(unix)]
            fs::set_permissions(path, fs::Permissions::from_mode(0o640)).unwrap();
        }
        let ws = s.open();
        let before = s.snapshot();
        let a = ws.read(&id()).unwrap().revision;
        let edits = Change {
            status: Some(Status::Active),
            next: Some("核对".into()),
            ..owner(" Lin ")
        };
        let preview = ws.preview(&id(), &edits, Some(&a)).unwrap();
        assert_eq!(preview.revision, a);
        assert_eq!(preview.body.as_deref(), Some(wanted));
        assert_eq!(before, s.snapshot());
        let saved = ws.update(&id(), &edits, Some(&a)).unwrap();
        assert!(saved.body.is_none());
        assert_ne!(saved.revision, a);
        assert_eq!(saved.revision, ws.read(&id()).unwrap().revision);
        assert_eq!(fs::read_to_string(s.task()).unwrap(), wanted);
        #[cfg(unix)]
        assert_eq!(
            s.task().metadata().unwrap().permissions().mode() & 0o777,
            0o640
        );
        assert_eq!(fs::read_to_string(other).unwrap(), original);
        let after = s.snapshot();
        assert!(matches!(
            ws.update(&id(), &owner("stale"), Some(&a)),
            Err(Error::Conflict)
        ));
        assert_eq!(after, s.snapshot());
    }

    #[test]
    fn live_locks_block_updates_but_never_previews() {
        let s = Sandbox::new();
        let ws = s.open();
        for path in [
            s.root().join(WK_LOCK),
            s.root().join("task/draft").join(TASK_LOCK),
        ] {
            fs::write(&path, "other process").unwrap();
            let before = s.snapshot();
            assert!(ws.preview(&id(), &owner("test"), None).is_ok());
            assert!(matches!(
                ws.update(&id(), &owner("test"), None),
                Err(Error::Busy(_))
            ));
            assert_eq!(before, s.snapshot());
            fs::remove_file(path).unwrap();
        }
    }

    #[test]
    fn lock_cleanup_preserves_an_unrecognized_replacement() {
        let s = Sandbox::new();
        let ws = s.open();
        let path = s.root().join(WK_LOCK);
        let result = Lock::with(&ws.dir, WK_LOCK, |_| {
            fs::remove_file(&path)?;
            fs::write(&path, "replacement")?;
            Ok(())
        });
        assert!(matches!(result, Err(Error::Cleanup(WK_LOCK))));
        assert_eq!(fs::read_to_string(path).unwrap(), "replacement");
    }

    #[test]
    fn two_writers_can_commit_only_one_distinct_edit_of_one_revision() {
        let s = Sandbox::new();
        let ws = s.open();
        let revision = ws.read(&id()).unwrap().revision;
        let barrier = Barrier::new(2);
        let attempt = |name: &str| {
            let edits = owner(name);
            barrier.wait();
            ws.update(&id(), &edits, Some(&revision))
        };
        let [a, b] = std::thread::scope(|scope| {
            let a = scope.spawn(|| attempt("Ada"));
            let b = scope.spawn(|| attempt("Lee"));
            [a.join().unwrap(), b.join().unwrap()]
        });
        let (ok, err) = if a.is_ok() { (a, b) } else { (b, a) };
        let ok = ok.unwrap();
        assert!(matches!(err, Err(Error::Busy(_) | Error::Conflict)));
        let after = ws.read(&id()).unwrap();
        assert_eq!(after.revision, ok.revision);
        assert_eq!(after.task.owner, ok.task.owner);
        assert_eq!(after.body.unwrap(), CARD.replace("Kim", &ok.task.owner));
        assert!(!s.root().join(WK_LOCK).exists());
        assert!(!s.root().join("task/draft").join(TASK_LOCK).exists());
    }

    #[test]
    fn excluded_targets_and_symlinks_cannot_be_written() {
        let s = Sandbox::new();
        let local = s.root().join("workspace-kit.local.json");
        for pattern in ["dr?ft", "T*.md", ".wk-update.*", "task"] {
            fs::write(&local, format!(r#"{{"exclude":["{pattern}"]}}"#)).unwrap();
            let ws = Workspace::open(&s.root()).unwrap();
            let before = s.snapshot();
            assert!(matches!(
                ws.preview(&id(), &owner("No"), None),
                Err(Error::Excluded)
            ));
            assert!(matches!(
                ws.update(&id(), &owner("No"), None),
                Err(Error::Excluded)
            ));
            assert_eq!(before, s.snapshot());
        }
        fs::remove_file(local).unwrap();
        for relative in [TASK, "task/draft", "task"] {
            let path = s.root().join(relative);
            let other = s.0.join("outside");
            fs::rename(&path, &other).unwrap();
            symlink(&other, &path).unwrap();
            let ws = Workspace::open(&s.root()).unwrap();
            let before = s.snapshot();
            assert!(ws.read(&id()).is_err());
            assert!(ws.preview(&id(), &owner("No"), None).is_err());
            assert!(ws.update(&id(), &owner("No"), None).is_err());
            assert_eq!(before, s.snapshot());
            fs::remove_file(&path).unwrap();
            fs::rename(other, path).unwrap();
        }
    }

    #[test]
    fn invalid_cards_refs_and_readonly_targets_survive_failed_updates() {
        let s = Sandbox::new();
        let ws = s.open();
        for field in [
            "- Status: active",
            "    - Owner: fake",
            "- Parent: draft",
            "- Parent: missing",
            "- Domain: unknown",
            "- Task Copies: repo",
            "- Repos: repo",
            "<!-- no closing tag",
        ] {
            fs::write(
                s.task(),
                CARD.replace("## Goal", &format!("{field}\n## Goal")),
            )
            .unwrap();
            let before = s.snapshot();
            assert!(ws.preview(&id(), &owner("No"), None).is_err());
            assert!(ws.update(&id(), &owner("No"), None).is_err());
            assert_eq!(before, s.snapshot());
        }
        fs::write(s.task(), CARD).unwrap();
        read_only(&s.task(), 0o444);
        let before = s.snapshot();
        assert!(matches!(
            ws.update(&id(), &owner("No"), None),
            Err(Error::ReadOnly)
        ));
        assert_eq!(before, s.snapshot());
    }

    #[test]
    fn nested_git_or_broken_marker_ends_discovery() {
        let s = Sandbox::new();
        let docs = s.root().join("task/draft/docs");
        fs::write(docs.join(".git"), "gitdir: ignored").unwrap();
        assert!(matches!(Workspace::discover(&docs), Err(Error::Outside)));
        fs::write(docs.join("workspace-kit.json"), "[2,\"test\",\"Name\",[]]").unwrap();
        assert!(matches!(
            Workspace::discover(&docs),
            Err(Error::InvalidConfig)
        ));
        assert!(Workspace::open(&s.root()).unwrap().current_task().is_err());
    }
}
