//! Every fixture is disposable. The examples, application checkout and user configuration stay untouched.
use super::*;
use Language::{Chinese, English};
use fixtures::identity;
use serde_json::json;

fn child() -> TaskId {
    TaskId::new("child").unwrap()
}

fn extended(s: &Sandbox) -> Workspace {
    s.shared(json!({
        "repositories":{"app":"studio/app","kit":"studio/kit"},
        "links":{"other":{"id":"team","path":"../other"}},
        "checks":{"ignored":{"description":"No execution","command":["never-invoke"]}},
        "exclude":["hidden[0-9]"]
    }));
    s.local(json!({"exclude":["private*"],"repositories":{"app":"../checkout"},"links":{"other":"../mapped"}}));
    s.guide("domains/eng", "Engineering");
    s.guide("domains/review", "Review");
    Workspace::open(&s.root()).unwrap()
}

fn metadata() -> Change {
    Change {
        parent: Some("draft".into()),
        domain: Some("eng".into()),
        related: Some("review".into()),
        repositories: Some("app, kit".into()),
        task_copies: Some("kit".into()),
        ..owner("Lin")
    }
}

#[test]
fn extended_workspaces_support_preview_commit_move_and_reopening() {
    let s = Sandbox::new();
    let ws = extended(&s);
    let editor = ws.task_editor();
    let t = editor
        .create(&child(), "dev", Chinese, &metadata())
        .unwrap();
    assert_eq!(t.parent_id, Some(id()));
    assert_eq!(t.domain, "eng");
    assert_eq!(t.related_domains, ["review"]);
    assert_eq!(t.repositories, ["app", "kit"]);
    assert_eq!(t.task_copies, ["kit"]);
    assert_eq!(t.status, Status::Planned);
    let dir = s.root().join("task/child");
    assert_eq!(fs::read_dir(&dir).unwrap().count(), 2);
    fs::create_dir(dir.join("docs")).unwrap();
    let original = ws.read(&child()).unwrap();
    let clear = Change {
        status: Some(Status::Review),
        next: Some("Check receipt".into()),
        owner: Some(String::new()),
        parent: Some(String::new()),
        domain: Some(String::new()),
        related: Some(String::new()),
        repositories: Some(String::new()),
        task_copies: Some(String::new()),
    };
    let before = s.snapshot();
    assert!(matches!(
        editor.archive(&child()),
        Err(Error::CopiesInUse(_))
    ));
    let preview = editor
        .preview(&child(), &clear, Some(&original.revision))
        .unwrap();
    assert_eq!(preview.revision, original.revision);
    let body = preview.body.unwrap();
    assert!(body.contains("- 当前状态：待评审\n- 下一步：Check receipt"));
    assert!(preview.task.parent_id.is_none() && preview.task.domain.is_empty());
    assert!(preview.task.repositories.is_empty() && preview.task.task_copies.is_empty());
    assert!(preview.task.related_domains.is_empty() && preview.task.owner.is_empty());
    assert_eq!(before, s.snapshot());
    let committed = editor
        .update(&child(), &clear, Some(&preview.revision))
        .unwrap();
    assert!(committed.body.is_none());
    assert_eq!(committed.revision, Revision::of(&body));
    let before = s.snapshot();
    assert!(matches!(
        editor.update(&child(), &metadata(), Some(&original.revision)),
        Err(Error::Conflict)
    ));
    assert_eq!(before, s.snapshot());
    let discovered = Workspace::discover(&dir.join("docs")).unwrap();
    let archived = editor.archive(&child()).unwrap();
    assert!(archived.archived && archived.path == "archive/child/TASK.md");
    assert!(matches!(discovered.current_task(), Err(Error::Conflict)));
    let before = s.snapshot();
    assert!(editor.update(&child(), &owner("No"), None).is_err());
    assert!(editor.preview(&child(), &owner("No"), None).is_err());
    assert!(
        editor
            .create(&child(), "dev", English, &Change::default())
            .is_err()
    );
    assert_eq!(before, s.snapshot());
    let archive = ws.read_task(&child(), TaskArea::Archive).unwrap();
    assert_eq!(archive.revision, committed.revision);
    assert!(!editor.restore(&child()).unwrap().archived);
    assert_eq!(ws.read(&child()).unwrap().body.unwrap(), body);
    editor
        .update(&child(), &owner("OK"), Some(&archive.revision))
        .unwrap();
    assert_eq!(
        Workspace::open(&s.root())
            .unwrap()
            .read(&child())
            .unwrap()
            .task
            .owner,
        "OK"
    );
}

#[test]
fn legacy_cards_keep_their_kind_handoff_and_revision_across_restore() {
    let s = Sandbox::new();
    s.put("archive/child/TASK.md", CARD);
    s.put("archive/child/AGENTS.md", "Review only");
    s.put("archive/child/docs/source", "old material");
    s.put("templates/task/article/TASK.md", [0xff]);
    let ws = s.open();
    let before = s.snapshot();
    for (area, expected) in [(TaskArea::Active, id()), (TaskArea::Archive, child())] {
        let list = ws
            .inventory(&Filter {
                area,
                kind: Some("article".into()),
                ..Default::default()
            })
            .unwrap();
        assert!(!list.incomplete());
        assert_eq!(list.tasks.len(), 1);
        assert_eq!(list.tasks[0].id, expected);
        let old = ws.read_task(&expected, area).unwrap();
        assert_eq!(old.summary().unwrap().authorization, "Review only.");
        assert_eq!(old.revision, Revision::of(CARD));
    }
    assert_eq!(before, s.snapshot());
    ws.task_editor().restore(&child()).unwrap();
    let restored = ws.read(&child()).unwrap();
    assert_eq!(restored.revision, Revision::of(CARD));
    assert_eq!(restored.body.as_deref(), Some(CARD));
    assert_eq!(
        fs::read(s.root().join("task/child/AGENTS.md")).unwrap(),
        b"Review only"
    );
    assert_eq!(
        fs::read(s.root().join("task/child/docs/source")).unwrap(),
        b"old material"
    );
}

#[test]
fn classification_cannot_select_material_or_inject_card_fields() {
    for lang in [English, Chinese] {
        let mut expected = None;
        for kind in [
            "general",
            "dev",
            "article",
            "prd",
            "audit_v2",
            &"a".repeat(80),
        ] {
            let s = Sandbox::new();
            s.put(
                "templates/task/article/TASK.md",
                "# Private\n- Status: planned\n## Scope and authorization\nPublish",
            );
            s.put("templates/task/article/directories.txt", "local\ndocs");
            s.put("templates/task/article/docs/note", [0xff]);
            symlink("../../task/draft", s.root().join("templates/task/dev")).unwrap();
            s.local(json!({"exclude":["local","docs",".gitignore","prd"]}));
            let ws = Workspace::open(&s.root()).unwrap();
            let task = ws
                .task_editor()
                .create(&child(), kind, lang, &Change::default())
                .unwrap();
            assert_eq!(task.kind, kind);
            assert_eq!(task.status, Status::Planned);
            let result = ws.read(&child()).unwrap();
            assert!(result.summary().unwrap().authorization.is_empty());
            let dir = s.root().join("task/child");
            assert_eq!(fs::read_dir(&dir).unwrap().count(), 2);
            let contents = (
                result.body.unwrap().replace(kind, "CLASS"),
                fs::read(dir.join("AGENTS.md")).unwrap(),
            );
            assert_eq!(expected.get_or_insert_with(|| contents.clone()), &contents);
        }
    }
    let s = Sandbox::new();
    let ws = s.open();
    let before = s.snapshot();
    for kind in [
        "",
        "Dev",
        "../x",
        "a/b",
        " x",
        "prd\n- Owner: Sam",
        &"a".repeat(81),
    ] {
        assert!(matches!(
            ws.task_editor()
                .create(&child(), kind, English, &Change::default()),
            Err(Error::InvalidKind)
        ));
    }
    for change in [
        owner(&"x".repeat(65536)),
        owner("x\n- Status: active"),
        Change {
            parent: Some("child".into()),
            ..Default::default()
        },
        Change {
            domain: Some("missing".into()),
            ..Default::default()
        },
        Change {
            repositories: Some("missing".into()),
            ..Default::default()
        },
        Change {
            task_copies: Some("missing".into()),
            ..Default::default()
        },
    ] {
        assert!(
            ws.task_editor()
                .create(&child(), "prd", English, &change)
                .is_err()
        );
    }
    assert_eq!(s.snapshot(), before);
}

#[test]
fn parents_cross_areas_but_never_cycles_excluded_paths_or_linked_domains() {
    let s = Sandbox::new();
    let ws = extended(&s);
    let editor = ws.task_editor();
    editor.archive(&id()).unwrap();
    editor
        .create(&child(), "general", English, &metadata())
        .unwrap();
    s.card("archive/old", "- Parent: loop");
    s.card("task/loop", "- Parent: old");
    s.card("task/hidden1", "");
    symlink("eng", s.root().join("domains/alias")).unwrap();
    let before = s.snapshot();
    for edits in [
        Change {
            parent: Some("child".into()),
            ..Default::default()
        },
        Change {
            parent: Some("old".into()),
            ..Default::default()
        },
        Change {
            parent: Some("hidden1".into()),
            ..Default::default()
        },
        Change {
            parent: Some("absent".into()),
            ..Default::default()
        },
        Change {
            domain: Some("alias".into()),
            ..Default::default()
        },
        Change {
            domain: Some("review".into()),
            ..Default::default()
        },
        Change {
            related: Some("eng,review".into()),
            ..Default::default()
        },
        Change {
            repositories: Some("kit,other".into()),
            ..Default::default()
        },
        Change {
            repositories: Some("app".into()),
            ..Default::default()
        },
        Change {
            task_copies: Some("kit,kit".into()),
            ..Default::default()
        },
        Change {
            related: Some("review\n- Owner: New".into()),
            ..Default::default()
        },
    ] {
        assert!(editor.preview(&child(), &edits, None).is_err(), "{edits:?}");
        assert!(editor.update(&child(), &edits, None).is_err(), "{edits:?}");
    }
    assert_eq!(s.snapshot(), before);
    editor.restore(&id()).unwrap();
    assert!(
        editor
            .update(
                &id(),
                &Change {
                    parent: Some("child".into()),
                    ..Default::default()
                },
                None
            )
            .is_err()
    );
}

#[test]
fn failed_staging_rolls_back_even_when_the_task_area_was_missing() {
    let s = Sandbox::new();
    fs::remove_dir_all(s.root().join("task")).unwrap();
    let ws = Workspace::open(&s.root()).unwrap();
    let before = s.snapshot();
    let result = ws.dir.with_new_dir("task", 0o755, |parent| {
        parent.with_new_dir(".stage", 0o700, |dir| {
            files::Staging::with(dir, |files| {
                files.write("TASK.md", "original")?;
                files.write("TASK.md", "collision")
            })
        })
    });
    assert!(result.is_err());
    assert_eq!(s.snapshot(), before);
    assert!(
        ws.task_editor()
            .create(&child(), "dev", English, &Change::default())
            .is_ok()
    );
}

#[test]
fn reused_handles_recheck_ancestors_and_configuration_before_every_operation() {
    for (path, text) in [
        ("task/draft/.git", "gitdir: new"),
        ("task/draft/docs/workspace-kit.json", CONFIG),
        ("workspace-kit.local.json", r#"{"exclude":["docs"]}"#),
        (
            "workspace-kit.json",
            r#"{"schemaVersion":2,"id":"different","name":"Studio"}"#,
        ),
    ] {
        let s = Sandbox::new();
        let ws = extended(&s);
        ws.task_editor()
            .create(&child(), "dev", English, &metadata())
            .unwrap();
        s.card("archive/past", "");
        let old = s.open();
        s.put(path, text);
        let before = s.snapshot();
        let e = old.task_editor();
        assert!(matches!(e.archive(&id()), Err(Error::Conflict)));
        assert!(matches!(
            e.restore(&TaskId::new("past").unwrap()),
            Err(Error::Conflict)
        ));
        assert!(matches!(
            e.create(&TaskId::new("new").unwrap(), "dev", English, &owner("")),
            Err(Error::Conflict)
        ));
        assert!(matches!(
            e.preview(&child(), &owner("No"), None),
            Err(Error::Conflict)
        ));
        assert!(matches!(
            e.update(&child(), &owner("No"), None),
            Err(Error::Conflict)
        ));
        assert_eq!(s.snapshot(), before);
    }
}

#[test]
fn moving_preserves_private_material_modes_and_inodes() {
    let s = Sandbox::new();
    let ws = Workspace::open(&s.root()).unwrap();
    for (p, body) in [
        ("local/.hidden/notes", b"\x00\xff".as_slice()),
        ("docs/HEAD", b"report"),
        ("docs/objects/data", b"ordinary"),
        ("output/final", b"done"),
    ] {
        s.put(&format!("task/draft/{p}"), body);
    }
    read_only(&s.task(), 0o440);
    fs::create_dir(s.root().join("archive")).unwrap();
    let file = "draft/local/.hidden/notes";
    let before = s.snapshot();
    let ino = identity(&s.root().join("task").join(file));
    ws.task_editor().archive(&id()).unwrap();
    assert_eq!(ino, identity(&s.root().join("archive").join(file)));
    ws.task_editor().restore(&id()).unwrap();
    assert_eq!(before, s.snapshot());
}

#[test]
fn archive_and_restore_reject_nested_projects_git_metadata_locks_and_unsafe_material() {
    for entries in [
        &["local/.hidden/.GiT"][..],
        &["docs/a/workspace-kit.json"],
        &["repo/file"],
        &["repos/empty/item"],
        &[
            "local/data/HEAD",
            "local/data/objects/x",
            "local/data/refs/y",
        ],
        &[
            "docs/.meta/HEAD",
            "docs/.meta/objects/x",
            "docs/.meta/worktrees/y",
        ],
        &["local/HEAD", "local/gitdir", "local/commondir"],
        &["docs/private-input"],
        &[TASK_LOCK],
        &["symlink"],
    ] {
        let s = Sandbox::new();
        let ws = extended(&s);
        s.card("archive/child", "");
        for base in ["task/draft", "archive/child"] {
            for item in entries {
                let path = format!("{base}/{item}");
                if *item == "symlink" {
                    symlink("TASK.md", s.root().join(path)).unwrap();
                } else {
                    s.put(&path, "unchanged");
                }
            }
        }
        let before = s.snapshot();
        assert!(ws.task_editor().archive(&id()).is_err(), "{entries:?}");
        assert!(ws.task_editor().restore(&child()).is_err(), "{entries:?}");
        assert_eq!(s.snapshot(), before);
    }
}

#[test]
fn collisions_never_follow_links_or_replace_foreign_targets() {
    let s = Sandbox::new();
    let ws = extended(&s);
    s.card("archive/child", "");
    s.put("archive/draft/another", "keep");
    symlink("../archive/child", s.root().join("task/child")).unwrap();
    let before = s.snapshot();
    let e = ws.task_editor();
    assert!(
        e.create(&child(), "general", English, &owner("No"))
            .is_err()
    );
    assert!(e.create(&id(), "general", English, &owner("No")).is_err());
    assert!(e.archive(&id()).is_err());
    assert!(e.restore(&child()).is_err());
    assert_eq!(before, s.snapshot());
}

#[test]
fn locks_and_protected_generated_files_block_the_correct_operations() {
    let s = Sandbox::new();
    let ws = extended(&s);
    s.card("archive/child", "");
    s.put(WK_LOCK, "held");
    let before = s.snapshot();
    let e = ws.task_editor();
    assert!(matches!(
        e.create(&TaskId::new("x").unwrap(), "dev", English, &owner("No")),
        Err(Error::Busy(WK_LOCK))
    ));
    assert!(matches!(
        e.update(&id(), &owner("No"), None),
        Err(Error::Busy(WK_LOCK))
    ));
    assert!(matches!(e.archive(&id()), Err(Error::Busy(WK_LOCK))));
    assert!(matches!(e.restore(&child()), Err(Error::Busy(WK_LOCK))));
    assert!(e.preview(&id(), &owner("Preview"), None).is_ok());
    assert_eq!(s.snapshot(), before);
    fs::remove_file(s.root().join(WK_LOCK)).unwrap();
    for name in [
        "TASK.md",
        "AGENTS.md",
        "another",
        "task",
        "archive",
        WK_LOCK,
    ] {
        s.local(json!({"exclude":[name]}));
        let ws = Workspace::open(&s.root()).unwrap();
        let before = s.snapshot();
        assert!(
            ws.task_editor()
                .create(
                    &TaskId::new("another").unwrap(),
                    "dev",
                    English,
                    &owner("No")
                )
                .is_err(),
            "{name}"
        );
        assert_eq!(before, s.snapshot());
    }
}

#[test]
fn two_creators_and_two_movers_never_replace_a_winner() {
    let s = Sandbox::new();
    let ws = extended(&s);
    for stage in 0..3 {
        let start = Barrier::new(2);
        let attempt = |user| {
            start.wait();
            let editor = ws.task_editor();
            match stage {
                0 => editor.create(&child(), "dev", English, &owner(user)),
                1 => editor.archive(&child()),
                _ => editor.restore(&child()),
            }
        };
        let (a, b) = std::thread::scope(|scope| {
            let other = scope.spawn(|| attempt("B"));
            (attempt("A"), other.join().unwrap())
        });
        assert_ne!(a.is_ok(), b.is_ok(), "{a:?} {b:?}");
        let winner = a.or(b).unwrap();
        let area = if stage == 1 {
            TaskArea::Archive
        } else {
            TaskArea::Active
        };
        assert_eq!(
            winner.owner,
            ws.read_task(&child(), area).unwrap().task.owner
        );
        assert!(!s.root().join(WK_LOCK).exists());
    }
}

#[test]
fn private_staging_rejects_untracked_entries_and_does_not_delete_them() {
    let s = Sandbox::new();
    let root = Directory::root(&s.root()).unwrap();
    let result = root.with_new_dir("stage", 0o700, |dir| {
        files::Staging::with(dir, |pending| {
            pending.write("AGENTS.md", "guide")?;
            pending.write("TASK.md", "expected")?;
            s.put("stage/foreign", "keep");
            assert!(matches!(pending.check(), Err(Error::Conflict)));
            Err::<(), _>(Error::Conflict)
        })
    });
    assert!(matches!(result, Err(Error::StagingCleanup)));
    assert_eq!(fs::read(s.root().join("stage/foreign")).unwrap(), b"keep");
    assert!(!s.root().join("stage/TASK.md").exists());
    assert!(!s.root().join("stage/AGENTS.md").exists());
}

#[test]
fn empty_destinations_cannot_be_replaced_even_after_the_initial_check() {
    let s = Sandbox::new();
    let root = Directory::root(&s.root()).unwrap();
    assert!(root.vacant("archive").unwrap());
    fs::create_dir(s.root().join("archive")).unwrap();
    let before = s.snapshot();
    assert!(root.rename_new("task", &root, "archive").is_err());
    assert_eq!(s.snapshot(), before);
}

#[test]
fn special_files_and_linked_area_directories_block_both_move_directions() {
    let s = Sandbox::new();
    let ws = extended(&s);
    let e = ws.task_editor();
    #[cfg(unix)]
    {
        let path = s.root().join("task/draft/fifo");
        rustix::fs::mkfifoat(
            rustix::fs::CWD,
            &path,
            rustix::fs::Mode::from_raw_mode(0o600),
        )
        .unwrap();
        assert!(matches!(e.archive(&id()), Err(Error::UnsafeMove)));
        fs::remove_file(path).unwrap();
    }
    symlink("context", s.root().join("archive")).unwrap();
    let before = s.snapshot();
    assert!(e.archive(&id()).is_err());
    assert!(e.restore(&child()).is_err());
    assert!(
        e.create(&child(), "general", English, &owner("No"))
            .is_err()
    );
    assert_eq!(before, s.snapshot());
}

#[test]
fn lexical_root_selection_precedes_link_resolution_for_every_core_operation() {
    let s = Sandbox::new();
    s.init("other");
    let a = s.root();
    let b = s.0.join("other");
    symlink("../other/task/draft", a.join("via")).unwrap();
    symlink("../other", a.join("direct")).unwrap();
    let crossing = a.join("via/../..");
    assert_eq!(crossing.canonicalize().unwrap(), b);
    // One parent cancels "via". The second parent goes back to the sandbox.
    assert!(Workspace::open(&crossing).is_err());
    let path = a.join("via/../absent/../.");
    let handle = Workspace::open(&path).unwrap();
    let peer = Workspace::open(&a.join("direct")).unwrap();
    let found = Workspace::discover(&path.join("task/draft/docs")).unwrap();
    assert_eq!(handle.root(), a);
    assert_eq!(found.root(), a);
    assert_eq!(found.current_task().unwrap(), id());
    assert_eq!(peer.root(), b);
    assert_eq!(handle.id(), peer.id());
    let same = peer.read(&id()).unwrap().revision;
    assert_eq!(same, found.read(&id()).unwrap().revision);
    let edit = handle.task_editor();
    let before = s.snapshot();
    edit.preview(&id(), &owner("A"), Some(&same)).unwrap();
    assert_eq!(before, s.snapshot());
    edit.create(&child(), "dev", English, &owner("A")).unwrap();
    assert!(!b.join("task/child").exists());
    edit.update(&id(), &owner("A"), Some(&same)).unwrap();
    assert_eq!(found.read(&id()).unwrap().task.owner, "A");
    edit.archive(&id()).unwrap();
    assert!(a.join("archive/draft/TASK.md").is_file());
    assert!(matches!(found.read(&id()), Err(Error::Conflict)));
    assert!(!b.join("archive").exists());
    edit.restore(&id()).unwrap();
    assert_eq!(handle.read(&id()).unwrap().task.owner, "A");
    assert_eq!(fs::read_to_string(b.join(TASK)).unwrap(), CARD);
    peer.task_editor()
        .update(&id(), &owner("B"), Some(&same))
        .unwrap();
    assert_eq!(handle.read(&id()).unwrap().task.owner, "A");
    assert_eq!(peer.read(&id()).unwrap().task.owner, "B");
    assert!(matches!(
        Workspace::open(Path::new("via/..")),
        Err(Error::Outside)
    ));
    assert_eq!(
        files::clean_absolute(Path::new("/../../../a/b/../../c")).unwrap(),
        Path::new("/c")
    );
}

#[test]
fn staged_card_cannot_be_published_with_foreign_markers_or_checkouts() {
    for foreign in [
        "workspace-kit.json",
        "workspace-kit.local.json",
        "repos/unregistered",
        "repo",
        ".git",
        TASK_LOCK,
    ] {
        let s = Sandbox::new();
        let root = Directory::root(&s.root()).unwrap();
        let result = root.with_new_dir("stage", 0o700, |dir| {
            files::Staging::with(dir, |pending| {
                pending.write("TASK.md", "planned")?;
                pending.write("AGENTS.md", "instructions")?;
                s.put(&format!("stage/{foreign}"), "keep");
                assert!(matches!(pending.check(), Err(Error::Conflict)));
                Err::<(), _>(Error::Conflict)
            })
        });
        assert!(matches!(result, Err(Error::StagingCleanup)));
        assert_eq!(
            fs::read(s.root().join("stage").join(foreign)).unwrap(),
            b"keep"
        );
        assert!(!s.root().join("stage/TASK.md").exists());
    }
}

#[test]
fn staging_rejects_collisions_and_never_adopts_foreign_files() {
    let s = Sandbox::new();
    s.put("stage/foreign", "keep");
    let dir = Directory::root(&s.root().join("stage")).unwrap();
    let before = s.snapshot();
    let result = files::Staging::with(&dir, |pending| {
        assert!(pending.write("foreign", "overwrite").is_err());
        assert!(pending.write("../escape", "test").is_err());
        pending.write("caf\u{e9}", "one")?;
        // Some volumes identify the two Unicode spellings as the same file.
        if dir.vacant("cafe\u{301}")? {
            pending.write("cafe\u{301}", "two")?;
        } else {
            assert!(pending.write("cafe\u{301}", "two").is_err());
        }
        Err::<(), _>(Error::Conflict)
    });
    assert!(matches!(result, Err(Error::Conflict)));
    assert_eq!(before, s.snapshot());
}

#[test]
fn staged_card_rejects_same_size_edits_before_publication() {
    let s = Sandbox::new();
    let root = Directory::root(&s.root()).unwrap();
    let before = s.snapshot();
    let result = root.with_new_dir("stage", 0o700, |dir| {
        files::Staging::with(dir, |pending| {
            pending.write("TASK.md", "planned")?;
            s.put("stage/TASK.md", "changed");
            pending.check()
        })
    });
    assert!(matches!(result, Err(Error::Conflict)));
    assert_eq!(before, s.snapshot());
}

#[test]
fn structured_fields_never_dispatch_options_or_implicitly_commit_a_preview() {
    let s = Sandbox::new();
    let ws = s.open();
    let editor = ws.task_editor();
    let change = Change {
        next: Some("--root=../other".into()),
        ..owner("--dry-run")
    };
    let old = ws.read(&id()).unwrap();
    let before = s.snapshot();
    let preview = editor.preview(&id(), &change, Some(&old.revision)).unwrap();
    assert_eq!(preview.task.owner, "--dry-run");
    assert_eq!(preview.task.next, "--root=../other");
    assert_eq!(old.revision, preview.revision);
    assert_eq!(before, s.snapshot());
    let result = editor
        .update(&id(), &change, Some(&preview.revision))
        .unwrap();
    assert_eq!(json!(result.task), json!(preview.task));
    assert_eq!(preview.body, ws.read(&id()).unwrap().body);
    let written = s.snapshot();
    assert!(matches!(
        editor.update(&id(), &owner(""), Some(&old.revision)),
        Err(Error::Conflict)
    ));
    assert_eq!(written, s.snapshot());
}

#[test]
fn cleanup_failure_after_replacement_requires_readback_and_preserves_foreign_lock() {
    let s = Sandbox::new();
    let ws = s.open();
    let old = ws.read(&id()).unwrap();
    let edited = ws
        .task_editor()
        .preview(&id(), &owner("Saved"), Some(&old.revision))
        .unwrap();
    let result = ws.with_write_lock(|root_lock| {
        let dir = ws.update_dir(&id())?;
        Lock::with(&dir, TASK_LOCK, |lock| {
            lock.write(edited.body.as_deref().unwrap(), 0o600)?;
            root_lock.check()?;
            lock.replace("TASK.md")
        })?;
        // Another process owns the pathname now. The first card was
        // replaced successfully but a normal lock release must fail.
        fs::rename(s.root().join(WK_LOCK), s.root().join("original-lock"))?;
        fs::write(s.root().join(WK_LOCK), "other writer")?;
        Ok(())
    });
    assert!(matches!(result, Err(Error::Cleanup(WK_LOCK))));
    let current = ws.read(&id()).unwrap();
    assert_eq!(current.body, edited.body);
    assert_ne!(current.revision, old.revision);
    let after = s.snapshot();
    assert!(matches!(
        ws.task_editor()
            .update(&id(), &owner("Again"), Some(&old.revision)),
        Err(Error::Busy(WK_LOCK))
    ));
    assert_eq!(after, s.snapshot());
    assert_eq!(fs::read(s.root().join(WK_LOCK)).unwrap(), b"other writer");
    assert!(!s.root().join("task/draft/.wk-update.lock").exists());
}
