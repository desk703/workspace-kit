use super::*;
use crate::files::InitialFiles;

fn initialize(root: &Path) -> Result<Workspace> {
    Workspace::init(root, Some("sample"), None, TemplateLanguage::English)
}

#[test]
fn init_returns_a_checked_root_handle_and_uses_the_requested_basename() {
    let s = Sandbox::new();
    let target = s.0.join("empty");
    fs::create_dir(&target).unwrap();
    let alias = s.0.join("linked");
    symlink(&target, &alias).unwrap();
    let w = initialize(&alias).unwrap();
    assert_eq!(w.root(), target);
    assert_eq!(w.location(), ".");
    assert_eq!(w.name(), "linked");
    assert_eq!(w.id().as_str(), "sample");
    assert_eq!(w.view().unwrap().scope, "workspace");
    let initial = s.snapshot();
    assert!(matches!(initialize(&alias), Err(Error::AlreadyInitialized)));
    assert_eq!(initial, s.snapshot());
    let moved = s.0.join("moved");
    fs::rename(&target, &moved).unwrap();
    fs::create_dir(&target).unwrap();
    initialize(&target).unwrap();
    let before = s.snapshot();
    assert!(matches!(w.view(), Err(Error::Conflict)));
    assert!(
        w.task_editor()
            .create(
                &TaskId::new("draft").unwrap(),
                "dev",
                TemplateLanguage::English,
                &Change::default()
            )
            .is_err()
    );
    assert_eq!(before, s.snapshot());
}

#[test]
fn generated_ids_are_distinct_and_the_local_settings_remain_in_force() {
    let s = Sandbox::new();
    let mut seen = std::collections::HashSet::new();
    for x in 0..6 {
        let w = s.0.join(format!("fresh-{x}"));
        fs::create_dir(&w).unwrap();
        fs::write(
            w.join("workspace-kit.local.json"),
            r#"{"exclude":["secret"]}"#,
        )
        .unwrap();
        let ws = Workspace::init(&w, None, Some("中文"), TemplateLanguage::Chinese).unwrap();
        assert!(seen.insert(ws.id().as_str().to_owned()));
        assert!(valid_id(ws.id().as_str()));
        let before = s.snapshot();
        assert!(
            ws.task_editor()
                .create(
                    &TaskId::new("secret").unwrap(),
                    "general",
                    TemplateLanguage::Chinese,
                    &Change::default()
                )
                .is_err()
        );
        assert_eq!(s.snapshot(), before);
        let guide = fs::read_to_string(w.join("AGENTS.md")).unwrap();
        assert!(guide.starts_with("# 工作入口\n") && guide.contains("wk update --check --json"));
    }
}

#[test]
fn marker_validation_counts_the_escaped_bytes_including_the_trailing_lf() {
    let s = Sandbox::new();
    let w = s.0.join("fresh");
    fs::create_dir(&w).unwrap();
    let before = s.snapshot();
    assert!(initialize(Path::new(".")).is_err());
    for id in ["", "X", "../../other", "_first", &"x".repeat(81)] {
        assert!(Workspace::init(&w, Some(id), None, TemplateLanguage::English).is_err());
        assert_eq!(before, s.snapshot());
    }
    let base = "{\n  \"id\": \"i\",\n  \"schemaVersion\": 2,\n  \"name\": \"\"\n}\n";
    let name = "a".repeat(65536 - base.len());
    for bad in [
        "\0",
        "a\nb",
        "\r",
        "　",
        &format!("{name}x"),
        &"<".repeat(11000),
    ] {
        assert!(Workspace::init(&w, Some("i"), Some(bad), TemplateLanguage::English).is_err());
        assert_eq!(before, s.snapshot());
    }
    Workspace::init(&w, Some("i"), Some(&name), TemplateLanguage::English).unwrap();
    assert_eq!(fs::read(w.join("workspace-kit.json")).unwrap().len(), 65536);
    assert_eq!(Workspace::open(&w).unwrap().name(), name);
}

#[test]
fn competing_initializers_publish_exactly_one_coherent_set() {
    let s = Sandbox::new();
    let w = s.0.join("race");
    fs::create_dir(&w).unwrap();
    let barrier = Barrier::new(2);
    let results = std::thread::scope(|scope| {
        let start = |id, lang| {
            barrier.wait();
            Workspace::init(&w, Some(id), Some(id), lang)
        };
        let a = scope.spawn(move || start("alpha", TemplateLanguage::English));
        let b = scope.spawn(move || start("beta", TemplateLanguage::Chinese));
        [a.join().unwrap(), b.join().unwrap()]
    });
    assert_eq!(results.iter().filter(|v| v.is_ok()).count(), 1);
    let reopened = Workspace::open(&w).unwrap();
    assert_eq!(reopened.id().as_str(), reopened.name());
    let guide = fs::read_to_string(w.join("AGENTS.md")).unwrap();
    assert_eq!(
        guide.starts_with("# Workspace\n"),
        reopened.name() == "alpha"
    );
    assert_eq!(guide.starts_with("# 工作入口\n"), reopened.name() == "beta");
    assert_eq!(fs::read_dir(&w).unwrap().count(), 4);
    assert!(w.join("context/.gitkeep").is_file());
}

#[test]
fn failed_publication_only_rolls_back_its_own_files() {
    let s = Sandbox::new();
    let dir = Directory::root(&s.0).unwrap();
    let file = s.0.join("AGENTS.md");
    let context = s.0.join("context");
    fs::create_dir(&context).unwrap();
    let held = dir.child("context").unwrap();
    for replace in [true, false] {
        let result = InitialFiles::publish(&dir, |pending| {
            pending.write(&held, ".gitkeep", "")?;
            pending.write(&dir, "AGENTS.md", "ours")?;
            pending.write(&dir, ".wk-init.json", "staged")?;
            if replace {
                fs::remove_file(&file).unwrap();
            }
            fs::write(&file, "peer").unwrap();
            assert!(pending.check().is_err());
            Err(Error::Conflict)
        });
        assert!(matches!(result, Err(Error::StagingCleanup)));
        assert_eq!(fs::read_to_string(&file).unwrap(), "peer");
        assert!(!s.0.join(".wk-init.json").exists());
        assert!(!context.join(".gitkeep").exists());
        fs::remove_file(&file).unwrap();
    }
    let before = s.snapshot();
    let result = InitialFiles::publish(&dir, |pending| {
        pending.write(&held, ".gitkeep", "")?;
        pending.write(&dir, "AGENTS.md", "ours")?;
        pending.write(&dir, "AGENTS.md", "collision")
    });
    assert!(result.is_err());
    assert_eq!(s.snapshot(), before);
}

// Reproduce the exact commit boundary without sleeps or a scheduler dependency.
// A peer may reuse all three visible files, then publish its
// own marker without ever taking our lock.
#[test]
fn peer_publication_protects_adopted_files_but_does_not_disable_normal_rollback() {
    for (peer, replace) in [(true, false), (true, true), (false, true), (false, false)] {
        let s = Sandbox::new();
        let w = s.0.join("new");
        fs::create_dir(&w).unwrap();
        fs::write(w.join("original"), "unchanged").unwrap();
        let dir = Directory::root(&w).unwrap();
        let guide = w.join("AGENTS.md");
        let mut adopted = None;
        let result = Lock::with(&dir, WK_LOCK, |_| {
            InitialFiles::publish(&dir, |files| {
                files.write(&dir, ".rules", "ignore")?;
                files.write(&dir, ".guide", "draft")?;
                files.write(&dir, ".marker", "candidate")?;
                dir.with_new_context(|context| {
                    InitialFiles::publish(&dir, |keep| {
                        keep.placeholder(context)?;
                        files.expose(".rules", ".gitignore")?;
                        files.expose(".guide", "AGENTS.md")?;
                        if replace {
                            fs::remove_file(&guide).unwrap();
                            fs::write(&guide, "replacement").unwrap();
                        }
                        if peer {
                            fs::write(w.join("workspace-kit.json"), CONFIG).unwrap();
                            let winner = Workspace::open(&w).unwrap();
                            assert_eq!(winner.view().unwrap().entries, ["context/"]);
                            adopted = Some(s.snapshot());
                            files.expose(".marker", "workspace-kit.json")
                        } else {
                            Err(Error::InitChanged)
                        }
                    })
                })
            })
        });
        assert!(result.is_err());
        assert_eq!(fs::read_to_string(w.join("original")).unwrap(), "unchanged");
        assert!(!w.join(WK_LOCK).exists() && !w.join(".marker").exists());
        if let Some(mut prior) = adopted {
            prior.retain(|(path, _, _)| path != &w.join(WK_LOCK) && path != &w.join(".marker"));
            assert_eq!(s.snapshot(), prior);
            assert_eq!(Workspace::open(&w).unwrap().name(), "Studio");
        } else {
            assert!(!w.join("context").exists());
            assert!(!w.join(".gitignore").exists());
            assert!(!w.join("workspace-kit.json").exists());
            assert_eq!(guide.exists(), replace);
            if replace {
                assert!(matches!(result, Err(Error::StagingCleanup)));
            }
        }
        if replace {
            assert_eq!(fs::read_to_string(&guide).unwrap(), "replacement");
        }
    }
}
