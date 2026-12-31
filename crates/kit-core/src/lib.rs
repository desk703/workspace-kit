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

mod config;
mod context;
mod discovery;
mod domain;
mod error;
mod files;
mod git;
mod language;
mod registration;
mod repo;
mod scan;
mod skill;
mod task;
pub mod todo;
mod tool;
mod validation;
mod view;
mod workspace;

use config::Config;
pub use discovery::{AGENTS_HEADER_BYTES, Capability, CapabilityKind, Search};
pub use error::{ConfigIssue, Error};
use files::{Directory, ExclusiveFile as Lock};
pub use language::Language;
pub use registration::RegistrationIssue;
pub use repo::{GitStatus, Repository, RepositoryWarning, VersionComparison};
pub use scan::Issue;
#[cfg(test)]
use std::path::{Path, PathBuf};
#[cfg(test)]
use task::TASK_LOCK;
pub use task::{
    Change, Detail, Filter, Inventory, ReferenceIssue, RepositoryVersion, Revision, Snapshot,
    Status, Summary, Task, TaskArea, TaskEditor, TaskId, VersionIssue, Versions, Warning,
};
pub use validation::{CheckIssue, Finding, Validation};
pub use view::View;
use workspace::WK_LOCK;
pub use workspace::{LinkState, LinkedWorkspace, Workspace, WorkspaceId, WorkspaceTree};

type Result<T> = std::result::Result<T, Error>;

// Match the v2 search contract's one-code-point, locale-independent lowercasing.
fn lowercase(text: &str) -> String {
    text.chars()
        .map(|c| c.to_lowercase().next().unwrap_or(c))
        .collect()
}

pub(crate) fn brief(value: &str, limit: usize) -> String {
    let mut short: String = value
        .trim()
        .chars()
        .take(limit + 1)
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect();
    if short.chars().count() > limit {
        short.pop();
        short.pop();
        short.push('…');
    }
    short
}

fn valid_id(s: &str) -> bool {
    (1..=80).contains(&s.len())
        && s.bytes().enumerate().all(|(i, c)| {
            c.is_ascii_lowercase() || c.is_ascii_digit() || (i > 0 && matches!(c, b'_' | b'-'))
        })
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
