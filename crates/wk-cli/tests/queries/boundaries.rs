//! Public binary regressions. The two physical copies deliberately have the
//! same workspace ID, task IDs, bytes and revisions.
use super::*;
use fixtures::identity;
use std::collections::BTreeMap;

#[derive(PartialEq, Eq, Debug)]
struct Item {
    mode: u32,
    inode: (u64, u64),
    contents: Vec<u8>,
}
type Snapshot = BTreeMap<PathBuf, Item>;

fn snapshot(path: &Path) -> Snapshot {
    fn collect(path: &Path, items: &mut Snapshot) {
        let info = path.symlink_metadata().unwrap();
        let contents = if info.is_symlink() {
            fs::read_link(path)
                .unwrap()
                .as_os_str()
                .as_encoded_bytes()
                .to_owned()
        } else if info.is_dir() {
            for item in fs::read_dir(path).unwrap() {
                collect(&item.unwrap().path(), items);
            }
            Vec::new()
        } else {
            fs::read(path).unwrap()
        };
        items.insert(
            path.to_owned(),
            Item {
                mode: fixtures::mode(&info),
                inode: identity(path),
                contents,
            },
        );
    }
    let mut state = BTreeMap::new();
    collect(path, &mut state);
    state
}

fn copies() -> (Fixture, PathBuf, PathBuf) {
    let f = Fixture::new();
    let a = f.0.join("a");
    let b = f.0.join("b");
    for root in [&a, &b] {
        put(
            root,
            "workspace-kit.json",
            r#"{"schemaVersion":2,"id":"studio","name":"Studio"}"#,
        );
        for folder in ["task/draft", "archive/past"] {
            put(
                root,
                &format!("{folder}/TASK.md"),
                "# Draft\n- Kind: general\n- Status: active\n",
            );
            put(root, &format!("{folder}/AGENTS.md"), "Read TASK.md");
            put(root, &format!("{folder}/local/data"), [0, 255]);
        }
    }
    fs::create_dir(b.join("child")).unwrap();
    symlink("../b/child", a.join("via")).unwrap();
    symlink("../b", a.join("direct")).unwrap();
    (f, a, b)
}

const WRITES: [&[&str]; 4] = [
    &["task", "new", "fresh"],
    &["task", "update", "draft", "--status=done"],
    &["task", "archive", "draft"],
    &["task", "restore", "past"],
];

#[test]
fn relative_and_absolute_roots_select_the_same_copy_for_reads_and_four_writes() {
    for requested in ["via/..", "via/./../missing/..", "direct", "direct/child/.."] {
        for absolute in [false, true] {
            let (_f, a, b) = copies();
            let (selected, other) = if requested.starts_with("direct") {
                (&b, &a)
            } else {
                (&a, &b)
            };
            let path = if absolute {
                a.join(requested)
            } else {
                PathBuf::from(requested)
            };
            let prefix = ["--root", path.to_str().unwrap()];
            let selected_before = snapshot(selected);
            let untouched = snapshot(other);
            let show = query(&a, &[&prefix[..], &["task", "show", "draft"]].concat());
            assert_eq!(show["root"], selected.to_str().unwrap());
            let revision = show["result"]["revision"].as_str().unwrap();
            assert_eq!(
                revision,
                query(other, &["task", "show", "draft"])["result"]["revision"]
            );
            assert_eq!(selected_before, snapshot(selected));
            for args in WRITES {
                let mut cmd = [&prefix[..], args].concat();
                if args[1] == "update" {
                    cmd.extend(["--if-match", revision]);
                }
                let result = query(&a, &cmd);
                assert_eq!(result["root"], selected.to_str().unwrap());
                assert_eq!(untouched, snapshot(other));
                match args[1] {
                    "new" => assert!(selected.join("task/fresh/TASK.md").is_file()),
                    "update" => assert!(
                        fs::read_to_string(selected.join("task/draft/TASK.md"))
                            .unwrap()
                            .contains("Status: done")
                    ),
                    "archive" => assert!(
                        selected.join("archive/draft/local/data").is_file()
                            && !selected.join("task/draft").exists()
                    ),
                    "restore" => assert!(
                        selected.join("task/past/local/data").is_file()
                            && !selected.join("archive/past").exists()
                    ),
                    _ => unreachable!(),
                }
            }
        }
    }
}

#[test]
fn relative_parent_uses_only_a_verified_logical_shell_directory() {
    for valid in [true, false] {
        let (_f, a, b) = copies();
        let (logical, selected, other) = if valid && cfg!(unix) {
            (a.join("via"), &a, &b)
        } else {
            (a.clone(), &b, &a)
        };
        let before = snapshot(other);
        let result = Command::new(candidate())
            .current_dir(b.join("child"))
            .env_clear()
            .env("PWD", logical)
            .args(["--json", "task", "new", "receipt", "--root=.."])
            .output()
            .unwrap();
        assert!(result.status.success(), "{result:?}");
        assert_eq!(
            serde_json::from_slice::<Value>(&result.stdout).unwrap()["root"],
            selected.to_str().unwrap()
        );
        assert!(selected.join("task/receipt/TASK.md").is_file());
        assert_eq!(before, snapshot(other));
    }
}

#[test]
fn parsing_never_restarts_dispatch_or_redirects_writes_after_a_terminator() {
    let (f, a, _b) = copies();
    let before = snapshot(&f.0);
    for prefix in [
        &["--", "--json"][..],
        &["--", "--root", "../b"],
        &["--", "--lang=zh"],
        &["--", "--"],
        &["task", "--help=false"],
        &["workspace", "-h=false"],
        &["task", "--"],
        &["workspace", "--json"],
        &["task", "list"],
        &["task", "show", "draft"],
        &["task", "new", "decoy", "--"],
        &["task", "task"],
        &["task", "--root", "../b"],
        &["--", "--help=false"],
        &["", "--json"],
        &["task", ""],
    ] {
        for write in WRITES {
            let args = [prefix, write].concat();
            run(&a, &args, false, 2);
            assert_eq!(before, snapshot(&f.0), "{args:?}");
        }
    }
    for cmd in [
        &["task"][..],
        &["workspace", "-h=false"],
        &["task", "--help=false"],
    ] {
        run(&a, cmd, false, 1);
    }
    for cmd in [
        &["task", "--help", "task", "archive", "draft"][..],
        &["--help", "task", "new", "tempting", "--help=false"],
        &["--", "--help", "task", "archive", "draft"],
        &["task", "restore", "past", "--help", "extra"],
        &["help", "task", "new", "decoy"],
    ] {
        assert!(run(&a, cmd, false, 0).contains("Run wk"));
        assert_eq!(before, snapshot(&f.0));
    }
    for write in WRITES {
        let args = [&["--"][..], write].concat();
        query(&a, &args);
    }
    let before = snapshot(&f.0);
    run(
        &a,
        &[
            "task", "update", "fresh", "--owner", "--", "--next", "--root", "--",
        ],
        true,
        2,
    );
    assert_eq!(before, snapshot(&f.0));
    let edited = query(
        &a,
        &[
            "task",
            "update",
            "fresh",
            "--owner=--",
            "--next=--root",
            "--",
        ],
    );
    assert_eq!(edited["result"]["task"]["owner"], "--");
    assert_eq!(edited["result"]["task"]["next"], "--root");
}

fn folded(root: &Path) -> bool {
    let alias = root.join("WORKSPACE-KIT.JSON");
    alias.exists() && identity(&alias) == identity(&root.join("workspace-kit.json"))
}

#[test]
fn files_directly_under_the_canonical_checkout_directory_are_always_rejected() {
    let (f, a, _) = copies();
    let template = a.join("templates/task/custom");
    put(&template, "TASK.md", "# <task-id>\n- Status: planned\n");
    put(&template, "repos/Other", "file");
    let before = snapshot(&f.0);
    for args in [
        &["task", "templates", "custom"][..],
        &["task", "new", "fresh", "--kind=custom"],
    ] {
        let msg = run(&a, args, true, 1);
        assert!(msg.contains("repos/Other"), "{msg}");
        assert_eq!(before, snapshot(&f.0));
    }
}

#[test]
fn preview_and_create_agree_on_aliases_in_material_and_directory_declarations() {
    let (f, a, _b) = copies();
    let aliases = folded(&a);
    let pairs = [
        ("WORKSPACE-KIT.JSON", "{}"),
        ("docs/Workspace-Kit.Local.Json", "{}"),
        ("DoCs", "file"),
        ("TEST", "file"),
        ("OUTPUT", "file"),
        ("REPOS", "file"),
        ("Local", "file"),
        ("Repo", "file"),
        ("Repos/Other", "file"),
        ("AgEntS.MD", "file"),
        ("DIRECTORIES.TXT", "file"),
        ("directories.txt", "docs/WORKSPACE-KIT.JSON"),
        ("directories.txt", "WORKSPACE-KIT.LOCAL.JSON/child"),
        ("directories.txt", "Repos/unregistered"),
        ("directories.txt", "REPO/data"),
        ("directories.txt", "TASK.Md/child"),
        ("directories.txt", "AgEntS.md"),
        ("directories.txt", "Papers/one\npapers/two"),
        ("directories.txt", "docs/note.md/nested"),
    ];
    for (i, (file, body)) in pairs.into_iter().enumerate() {
        let kind = format!("custom{i}");
        let template = a.join("templates/task").join(&kind);
        put(&template, "TASK.md", "# <task-id>\n- Status: planned\n");
        if body.contains("note.md") {
            put(&template, "docs/Note.md", "normal");
        }
        put(&template, file, body);
        let before = snapshot(&f.0);
        let exit = if aliases { 1 } else { 0 };
        run(&a, &["task", "templates", &kind], true, exit);
        assert_eq!(before, snapshot(&f.0));
        run(&a, &["task", "new", &kind, "--kind", &kind], true, exit);
        if aliases {
            assert_eq!(before, snapshot(&f.0), "{file} {body}");
        } else {
            assert!(a.join("task").join(kind).join("TASK.md").is_file());
        }
    }
}

#[test]
fn move_checks_actual_lock_checkout_and_git_slots_in_both_directions() {
    for material in [
        &[".WK-upDaTe.LoCk"][..],
        &["RePoS/note"],
        &["RepO/checkout/note"],
        &[
            "local/hidden/head",
            "local/hidden/ObJeCts/a",
            "local/hidden/ReFs/b",
        ],
        &[
            "docs/.meta/Head",
            "docs/.meta/Objects/a",
            "docs/.meta/WorkTrees/b",
        ],
        &["output/Head", "output/GitDir", "output/CommonDir"],
    ] {
        let (f, a, _b) = copies();
        for base in ["task/draft", "archive/past"] {
            for name in material {
                put(&a, &format!("{base}/{name}"), "preserve");
            }
        }
        let aliases = folded(&a);
        for args in [WRITES[2], WRITES[3]] {
            let before = snapshot(&f.0);
            let msg = run(&a, args, true, if aliases { 1 } else { 0 });
            if aliases {
                assert_eq!(before, snapshot(&f.0));
                assert!(
                    msg.contains(if material.len() > 1 {
                        "Git"
                    } else if material[0].starts_with('.') {
                        ".wk-update.lock"
                    } else {
                        "checkouts"
                    }),
                    "{msg}"
                );
            }
        }
    }
}

#[test]
fn harmless_lookalikes_do_not_block_an_ordinary_round_trip() {
    let (f, a, _b) = copies();
    for name in [
        "docs/Repos/note",
        "local/.WK-UPDATE.LOCK",
        "docs/Head",
        "docs/Objects/report",
        "docs/refs.txt",
        "Repos-old/file",
    ] {
        put(&a, &format!("task/draft/{name}"), "ordinary material");
    }
    fs::create_dir(a.join("task/draft/Repos")).unwrap();
    let before = snapshot(&f.0);
    query(&a, WRITES[2]);
    query(&a, &["task", "restore", "draft"]);
    assert_eq!(before, snapshot(&f.0));
}

#[test]
fn equivalent_unicode_directories_reuse_only_real_directories_and_preserve_names() {
    let (f, a, _) = copies();
    let template = a.join("templates/task/cafe");
    let nfc = "docs/caf\u{e9}";
    let nfd = "docs/cafe\u{301}";
    put(&template, "TASK.md", "# <task-id>\n- Status: planned\n");
    put(
        &template,
        "directories.txt",
        format!("{nfc}\n{nfd}\n{nfc}/数据\n{nfd}/原文\n"),
    );
    let before = snapshot(&f.0);
    let preview = query(&a, &["task", "templates", "cafe"]);
    assert_eq!(preview["result"]["directories"][0], nfc);
    assert_eq!(preview["result"]["directories"][1], nfd);
    assert_eq!(snapshot(&f.0), before);
    query(&a, &["task", "new", "first", "--kind=cafe"]);
    let first = a.join("task/first");
    assert!(first.join(nfc).join("数据").is_dir());
    assert!(first.join(nfd).join("原文").is_dir());

    put(&template, "directories.txt", format!("{nfc}\n"));
    put(&template, &format!("{nfd}/a.md"), "one <task-id>");
    let canonical = template.join(nfc).exists()
        && identity(&template.join(nfc)) == identity(&template.join(nfd));
    query(&a, &["task", "templates", "cafe"]);
    query(&a, &["task", "new", "second", "--kind=cafe"]);
    let second = a.join("task/second");
    assert!(second.join(nfc).is_dir());
    assert_eq!(
        fs::read(second.join(nfd).join("a.md")).unwrap(),
        b"one second"
    );
    assert_eq!(
        fs::read_dir(second.join("docs")).unwrap().count(),
        if canonical { 1 } else { 2 }
    );
    let before = snapshot(&f.0);
    query(&a, &["task", "archive", "second"]);
    query(&a, &["task", "restore", "second"]);
    assert_eq!(snapshot(&f.0), before);
}

#[test]
fn equivalent_unicode_file_directory_conflicts_fail_at_preview_and_creation() {
    for (file, dir) in [("caf\u{e9}", "cafe\u{301}"), ("cafe\u{301}", "caf\u{e9}")] {
        let (f, a, _) = copies();
        let template = a.join("templates/task/notes");
        put(&template, "TASK.md", "# X\n- Status: planned\n");
        put(&template, &format!("docs/{file}"), "file");
        put(&template, "directories.txt", format!("docs/{dir}/note\n"));
        let collides = template.join("docs").join(dir).is_file();
        let before = snapshot(&f.0);
        let exit = if collides { 1 } else { 0 };
        run(&a, &["task", "templates", "notes"], true, exit);
        assert_eq!(before, snapshot(&f.0));
        run(&a, &["task", "new", "reading", "--kind=notes"], true, exit);
        if collides {
            assert_eq!(before, snapshot(&f.0));
        } else {
            assert!(a.join("task/reading/docs").join(dir).join("note").is_dir());
            assert_eq!(
                fs::read(a.join("task/reading/docs").join(file)).unwrap(),
                b"file"
            );
        }
    }
}

#[test]
fn input_metadata_does_not_reserve_a_published_path_but_nested_material_does() {
    let (f, a, _) = copies();
    let t = a.join("templates/task/custom");
    put(&t, "TASK.md", "# <task-id>\n- Status: planned\n");
    put(&t, "docs/guide.md", "reader");
    for (id, path) in [
        ("plain", "directories.txt"),
        ("sub", "directories.txt/abc"),
        ("alias", "DiReCtOrIeS.TxT/abc"),
    ] {
        put(&t, "directories.txt", format!("{path}\n"));
        let before = snapshot(&f.0);
        let preview = query(&a, &["task", "templates", "custom"]);
        assert_eq!(preview["result"]["files"], json!(["docs/guide.md"]));
        assert_eq!(before, snapshot(&f.0));
        let task = query(&a, &["task", "new", id, "--kind=custom"]);
        assert_eq!(task["result"]["id"], id);
        let published = a.join("task").join(id);
        assert!(published.join(path).is_dir());
        assert_eq!(
            fs::read(published.join("docs/guide.md")).unwrap(),
            b"reader"
        );
    }
    put(&t, "notes/directories.txt", "material");
    let mut reserved = vec![
        "notes/directories.txt/abc",
        "TASK.md/sub",
        "AGENTS.md",
        "AGENTS.md/sub",
    ];
    if folded(&a) {
        reserved.extend(["NOTES/Directories.TXT/abc", "agENTS.MD/abc", "taSK.Md"]);
    }
    for path in reserved {
        put(&t, "directories.txt", path);
        let before = snapshot(&f.0);
        run(&a, &["task", "templates", "custom"], true, 1);
        run(&a, &["task", "new", "blocked", "--kind=custom"], true, 1);
        assert_eq!(snapshot(&f.0), before, "{path}");
    }
    put(&t, "directories.txt", "directories.txt/private");
    put(&a, "workspace-kit.local.json", r#"{"exclude":["private"]}"#);
    let before = snapshot(&f.0);
    run(&a, &["task", "templates", "custom"], true, 1);
    run(&a, &["task", "new", "blocked", "--kind=custom"], true, 1);
    assert_eq!(before, snapshot(&f.0));
}

/// Include directory mtimes: a lock acquired and then removed is also a failure.
fn untouched(path: &Path) -> (Snapshot, Vec<std::time::SystemTime>) {
    let files = snapshot(path);
    let modified = files
        .keys()
        .map(|p| p.symlink_metadata().unwrap().modified().unwrap())
        .collect();
    (files, modified)
}

#[test]
fn missing_values_and_cancelled_guards_are_usage_errors_before_workspace_access() {
    let (f, a, b) = copies();
    let before = untouched(&f.0);
    let reject = |args: &[&str]| {
        let message = run(&a, args, true, 2);
        assert!(!message.contains("secret"), "{message}");
        assert_eq!(before, untouched(&f.0), "{args:?}");
        message
    };
    for write in WRITES {
        for flag in ["--root", "-lang"] {
            for missing in [
                "--help",
                "-h=0",
                "--if-match=secret",
                "--root=../b",
                "-dry-run=1",
                "--",
            ] {
                for args in [
                    [&[flag, missing][..], write].concat(),
                    [write, &[flag, missing]].concat(),
                ] {
                    let msg = reject(&args);
                    assert!(msg.contains(flag) && msg.contains("value"), "{msg}");
                }
            }
        }
        for flags in [&["--help", "-h=0"][..], &["-h", "--help=false"]] {
            reject(&[write, flags].concat());
            reject(&[flags, write].concat());
        }
    }
    for field in [
        "--owner",
        "-parent",
        "--domain",
        "--related",
        "--repos",
        "--task-copies",
        "--kind",
        "--status",
        "-next",
        "--if-match",
    ] {
        let cmd = if field == "--kind" {
            WRITES[0]
        } else {
            WRITES[1]
        };
        for guard in [
            "--dry-run",
            "-dry-run=TRUE",
            "--if-match=secret",
            "-help",
            "--json",
            "--",
        ] {
            let msg = reject(&[&["--lang=zh"][..], cmd, &[field, guard]].concat());
            assert!(msg.contains(field) && msg.contains("值"), "{msg}");
        }
    }
    for flags in [
        &["--owner", "--dry-run", "--owner=Eve"][..],
        &["--owner", "--dry-rnu"],
        &["--owner", " --dry-run"],
        &["--next", "　--dry-run　"],
        &["--next", " -h "],
        &["--owner", " --help\t"],
        &["--owner", " --if-match=secret "],
        &["--dry-run=true", "-dry-run=0"],
        &["-dry-run=T", "--owner=Eve", "--dry-run=false", "--dry-run"],
        &["--dry-run", "--dry-run=F"],
        &["--if-match", "--dry-run", "--if-match=secret"],
    ] {
        reject(&[WRITES[1], flags].concat());
    }

    // Even a broken workspace or an existing lock cannot mask the parse error.
    put(&b, "workspace-kit.json", "invalid");
    put(&a, ".wk-write.lock", "other");
    let before = untouched(&f.0);
    for root in [".", "../b", "missing"] {
        let msg = run(
            &a,
            &[
                "--root",
                root,
                "task",
                "update",
                "draft",
                "--owner",
                "--dry-run",
            ],
            true,
            2,
        );
        assert!(msg.contains("--owner="), "{msg}");
        assert_eq!(before, untouched(&f.0));
    }
}

#[test]
fn intentional_literals_and_explicit_previews_are_unambiguous() {
    let (f, a, b) = copies();
    let before = untouched(&f.0);
    let p = query(
        &a,
        &[
            "task",
            "update",
            "draft",
            "--owner=--help",
            "--next=--root=../b",
            "-dry-run=0",
            "--dry-run=true",
            "-dry-run",
        ],
    );
    assert_eq!(p["result"]["task"]["owner"], "--help");
    assert_eq!(p["result"]["task"]["next"], "--root=../b");
    assert_eq!(before, untouched(&f.0));
    let peer = untouched(&b);
    let response = query(
        &a,
        &[
            "task",
            "update",
            "draft",
            "-owner=--dry-run",
            "--next",
            "--help is a word",
            "--dry-run=false",
        ],
    );
    assert_eq!(response["result"]["task"]["owner"], "--dry-run");
    assert_eq!(response["result"]["task"]["next"], "--help is a word");
    assert_eq!(
        response["result"]["task"],
        query(&a, &["task", "show", "draft"])["result"]["task"]
    );
    let cleared = query(&a, &["task", "update", "draft", "--owner=", "--next", "-5"]);
    assert!(cleared["result"]["task"].get("owner").is_none());
    assert_eq!(cleared["result"]["task"]["next"], "-5");
    assert_eq!(peer, untouched(&b));
}

#[test]
fn writes_cannot_replace_a_nonempty_root_or_revision_even_across_flag_sets() {
    let (f, a, b) = copies();
    let old = query(&a, &["task", "show", "draft"]);
    let current = old["result"]["revision"].as_str().unwrap();
    let stale = "0".repeat(64);
    let before = untouched(&f.0);
    for write in WRITES {
        for flags in [
            &["-root", "../b"][..],
            &["--root=../b", "--root=."],
            &["--root=", "--root=../b"],
            &["-root", "", "--root=."],
        ] {
            let root = &["--root=."][..];
            for args in [
                [root, write, flags].concat(),
                [root, flags, write].concat(),
                [write, root, flags].concat(),
            ] {
                let msg = run(&a, &args, true, 2);
                assert!(msg.contains("--root") && !msg.contains("../b"), "{msg}");
                assert_eq!(before, untouched(&f.0));
            }
        }
    }
    for flags in [
        &["--if-match", &stale, "-if-match", current][..],
        &["--if-match", current, "-if-match=", "--if-match", current],
        &[
            "--if-match",
            current,
            "--if-match",
            &stale,
            "--if-match",
            current,
        ],
    ] {
        let args = [WRITES[1], flags].concat();
        let msg = run(&a, &args, true, 2);
        assert!(msg.contains("--if-match") && !msg.contains(current) && !msg.contains(&stale));
        assert_eq!(before, untouched(&f.0));
    }
    let peer = untouched(&b);
    let saved = query(
        &a,
        &[
            "--root=.",
            "task",
            "update",
            "draft",
            "-root",
            ".",
            "--owner=old",
            "--owner=new",
            "--if-match",
            current,
            "-if-match",
            current,
        ],
    );
    assert_eq!(saved["result"]["task"]["owner"], "new");
    assert_eq!(
        saved["result"]["task"],
        query(&a, &["task", "show", "draft"])["result"]["task"]
    );
    assert_eq!(peer, untouched(&b));
}

#[test]
fn an_option_named_workspace_requires_explicit_literal_syntax() {
    let (f, a, b) = copies();
    let other = a.join("--dry-run");
    fs::rename(b, &other).unwrap();
    let before = untouched(&f.0);
    for write in WRITES {
        for key in ["--root", "-root"] {
            let args = [&[key, "--dry-run"][..], write].concat();
            run(&a, &args, true, 2);
            assert_eq!(before, untouched(&f.0));
        }
    }
    let first = untouched(&a.join("task"));
    let moved = query(&a, &["--root=--dry-run", "task", "archive", "draft"]);
    assert_eq!(moved["root"], other.to_str().unwrap());
    assert!(other.join("archive/draft/TASK.md").is_file());
    assert!(!other.join("task/draft").exists());
    assert_eq!(first, untouched(&a.join("task")));
}

#[test]
fn broken_stdout_never_hides_a_commit_or_implies_a_read_wrote_files() {
    for (language, wrote, reread) in [
        ("en", "committed", "read the task again"),
        ("zh", "已写入", "重新读取"),
    ] {
        let (f, a, b) = copies();
        let peer = untouched(&b);
        let fail = |args: &[&str], committed: bool| {
            let before = untouched(&f.0);
            let result = Command::new(candidate())
                .env_clear()
                .current_dir(&a)
                .env("WK_LANG", language)
                .arg("--json")
                .args(args)
                .stdout(broken_stdout())
                .output()
                .unwrap();
            assert_eq!(result.status.code(), Some(1), "{args:?}");
            let msg = String::from_utf8(result.stderr).unwrap();
            assert!(pipe_error(&msg) && !msg.contains("hidden-note"), "{msg}");
            assert_eq!(msg.contains(wrote), committed, "{args:?} {msg}");
            assert_eq!(msg.contains(reread), committed, "{args:?} {msg}");
            assert_eq!(before != untouched(&f.0), committed);
            assert_eq!(peer, untouched(&b));
        };
        fail(WRITES[0], true);
        let show = ["task", "show", "fresh"];
        let before = query(&a, &show);
        fail(&["task", "update", "fresh", "--next=hidden-note"], true);
        let saved = query(&a, &show);
        assert_eq!(saved["result"]["task"]["next"], "hidden-note");
        assert_ne!(saved["result"]["revision"], before["result"]["revision"]);
        fail(&show, false);
        fail(
            &["task", "update", "fresh", "--owner=Bob", "--dry-run"],
            false,
        );
        fail(&["task", "update", "fresh", "--owner=Bob", "--help"], false);
        fail(&["task", "archive", "fresh"], true);
        let archived = query(&a, &["task", "show", "fresh", "--archived"]);
        assert_eq!(archived["result"]["revision"], saved["result"]["revision"]);
        fail(&["task", "restore", "fresh"], true);
        assert_eq!(query(&a, &show), saved);
    }
}

#[test]
fn option_shaped_searches_and_sentences_remain_literal() {
    let (f, a, _) = copies();
    query(&a, &["task", "new", "a-draft"]);
    let before = untouched(&f.0);
    let result = query(&a, &["task", "list", "--query", "-draft"]);
    assert_eq!(ids(&result), ["a-draft"]);
    for term in [
        "--help",
        "--dry-run",
        "-h",
        "--",
        "--lang=zh",
        "--root",
        "-owner=Bob",
    ] {
        let split = query(&a, &["task", "list", "--query", term]);
        let explicit = query(&a, &["task", "list", &format!("--query={term}")]);
        assert_eq!(split, explicit, "{term}");
        assert!(ids(&split).is_empty());
    }
    let p = query(
        &a,
        &[
            "task",
            "update",
            "draft",
            "--owner=　--dry-run　",
            "--next",
            "--dry-run is a switch",
            "--dry-run",
        ],
    );
    assert_eq!(p["result"]["task"]["owner"], "--dry-run");
    assert_eq!(p["result"]["task"]["next"], "--dry-run is a switch");
    assert_eq!(before, untouched(&f.0));
}

#[test]
fn failure_context_distinguishes_named_locks_task_ids_and_protected_inputs() {
    let (f, a, _) = copies();
    for (lang, id_error, occupied, blocked, lock, copy) in [
        (
            "en",
            "invalid task ID",
            "task ID occupied",
            "path excluded",
            "file exists",
            "Task Copies",
        ),
        (
            "zh",
            "任务 ID 无效",
            "任务 ID 已被占用",
            "排除规则",
            "已存在",
            "任务副本",
        ),
    ] {
        let deny = |args: &[&str], markers: &[&str]| {
            let before = snapshot(&f.0);
            let msg = run(&a, &[&["--lang", lang][..], args].concat(), true, 1);
            assert!(markers.iter().all(|m| msg.contains(m)), "{args:?} {msg}");
            assert!(
                !msg.contains("hidden-item") && !msg.contains("private-data"),
                "{msg}"
            );
            assert_eq!(snapshot(&f.0), before);
        };
        deny(&["task", "new", "draft"], &[occupied, "draft"]);
        deny(&["task", "new", "past"], &[occupied, "past"]);
        deny(&["task", "restore", "../escape"], &[id_error, "../escape"]);
        put(&a, ".wk-write.lock", "private-data");
        for args in WRITES {
            deny(args, &[".wk-write.lock", lock]);
        }
        fs::remove_file(a.join(".wk-write.lock")).unwrap();
        put(&a, "task/draft/.wk-update.lock", "private-data");
        deny(WRITES[1], &["task/draft/.wk-update.lock", lock]);
        fs::remove_file(a.join("task/draft/.wk-update.lock")).unwrap();
        let old = fs::read(a.join("task/draft/TASK.md")).unwrap();
        put(
            &a,
            "task/draft/TASK.md",
            "# Draft\n- Kind: dev\n- Status: planned\n- Repos: work\n- Task Copies: work\n",
        );
        deny(WRITES[2], &["draft", copy]);
        put(&a, "task/draft/TASK.md", old);
        put(&a, "workspace-kit.local.json", r#"{"exclude":["hidden*"]}"#);
        for args in [
            &["task", "new", "fresh", "--domain=hidden-item"][..],
            &["task", "update", "draft", "--related=hidden-item"],
            &[
                "task",
                "update",
                "draft",
                "--dry-run",
                "--domain=hidden-item",
            ],
        ] {
            deny(
                args,
                &[blocked, if lang == "en" { "domain" } else { "领域" }],
            );
        }
        put(
            &a,
            "templates/task/custom/TASK.md",
            "# Entry\n- Status: planned\n",
        );
        put(&a, "templates/task/custom/directories.txt", "hidden-item");
        deny(
            &["task", "templates", "custom"],
            &["directories.txt", blocked],
        );
        deny(
            &["task", "new", "entry", "--kind=custom"],
            &["directories.txt", blocked],
        );
        fs::remove_file(a.join("templates/task/custom/directories.txt")).unwrap();
        put(&a, "templates/task/custom/extra", [0xff]);
        deny(&["task", "templates", "custom"], &["extra", "UTF-8"]);
        deny(
            &["task", "new", "entry", "--kind=custom"],
            &["extra", "UTF-8"],
        );
        fs::remove_dir_all(a.join("templates")).unwrap();
    }
}

#[test]
fn help_and_language_selection_cover_only_implemented_commands() {
    let (f, a, _) = copies();
    let before = untouched(&f.0);
    for (env, flags, locale, chinese) in [
        ("auto", &["--lang=en", "help"][..], "zh_CN", false),
        ("en", &["task", "new", "--lang=zh", "--help"], "C", true),
        ("zh", &["--lang=auto", "--help"], "POSIX", false),
        ("auto", &["--help"], "zh-Hant-TW", true),
        ("", &["--help"], "zh_CN", false),
    ] {
        let result = Command::new(candidate())
            .env_clear()
            .current_dir(&a)
            .env("WK_LANG", env)
            .env("LC_MESSAGES", locale)
            .env("LANG", "zh")
            .args(flags)
            .output()
            .unwrap();
        assert!(result.status.success() && result.stderr.is_empty());
        let text = String::from_utf8(result.stdout).unwrap();
        assert_eq!(text.contains("跟随系统"), chinese);
        for example in [
            "--owner=--dry-run",
            "--next=--help",
            "--if-match",
            "--root",
            "task new",
            "task restore",
            "task list",
            "workspace list",
            "wk workspace init [--name NAME] [--id ID]",
            "wk check [--json] [--git]",
            "wk check list",
            "wk check run NAME",
            "wk workspace link NAME PATH",
            "wk workspace unlink NAME",
            "wk repo add NAME OWNER/REPO",
            "wk repo remove NAME",
            "wk repo list [--task ID]",
            "wk repo path NAME [--task ID]",
            "wk repo status [NAME] [--task ID]",
            "--json",
            "wk find",
        ] {
            assert!(text.contains(example), "{text}");
        }
        assert!(text.contains("wk update [--check [--json] | --major]"));
    }
    assert_eq!(before, untouched(&f.0));
}

#[test]
fn help_explains_the_selected_options_without_opening_a_workspace() {
    let f = Fixture::new();
    let cases: &[(&[&str], &str, &str, &str)] = &[
        (&["find"], "--kind", "Capability type", "能力类型"),
        (
            &["workspace", "init"],
            "--id",
            "Stable workspace ID",
            "稳定的工作区 ID",
        ),
        (&["task", "list"], "--query", "ID or title", "ID 或标题"),
        (&["task", "new"], "--related", "comma-separated", "逗号分隔"),
        (
            &["task", "show"],
            "--handoff",
            "handoff summary",
            "交接清单",
        ),
        (
            &["task", "update"],
            "--next",
            "empty value clears",
            "空值可清除",
        ),
        (&["task", "update"], "--if-match", "revision", "任务卡版本"),
        (&["repo", "path"], "--task", "task ID", "任务 ID"),
        (&["check"], "--git", "isolation", "数据隔离"),
        (&["update"], "--check", "without installing", "不安装"),
    ];
    for &(command, flag, en, zh) in cases {
        for (lang, expected) in [("--lang=en", en), ("--lang=zh", zh)] {
            let help = run(&f.0, &[command, &[lang, "--help"]].concat(), false, 0);
            assert!(
                help.lines().any(|line| {
                    line.split_whitespace().next() == Some(flag) && line.contains(expected)
                }),
                "{help}"
            );
        }
    }
    assert!(fs::read_dir(&f.0).unwrap().next().is_none());
}

/// Verify both the ambiguous option and its literal form on the same card.
#[test]
fn human_output_and_stable_json_require_an_explicit_language_literal() {
    let f = Fixture::new();
    let root = &f.0;
    put(
        root,
        "workspace-kit.json",
        r#"{"schemaVersion":2,"id":"studio","name":"Studio"}"#,
    );
    run(root, &["task", "new", "sample", "--lang", "zh"], false, 0);
    let path = root.join("task/sample/TASK.md");
    let original = fs::read(&path).unwrap();
    let before = untouched(root);
    let initial = query(root, &["task", "show", "sample"]);
    // Independent SHA-256 digests of the expected sample bytes.
    let planned = "38996c06d86069ad00b059616051fc8e3143cbf1b4383e44584d45a962270652";
    let reviewed = "3fb716b44ca8ead9f0f8f4ea60ef8fc2ed369f2f90b33ded3ca69e9d4926c41e";
    assert_eq!(initial["result"]["revision"], planned);
    assert_eq!(
        initial["result"]["body"].as_str().unwrap().as_bytes(),
        original
    );
    assert_eq!(initial["result"]["task"]["status"], "planned");
    assert_eq!(untouched(root), before);

    let prefix = &["task", "update", "sample"][..];
    let suffix = &["--status", "review", "--owner", "英文 owner"][..];
    let ambiguous = [prefix, &["--next", "--lang=zh"], suffix].concat();
    // Check the actual file before asserting exit status so a legacy binary
    // fails on the unintended write itself, even when it reports success.
    let rejected = Command::new(candidate())
        .env_clear()
        .env("WK_LANG", "en")
        .env("PATH", "")
        .current_dir(root)
        .args(&ambiguous)
        .output()
        .unwrap();
    assert_eq!(
        fs::read(&path).unwrap(),
        original,
        "{ambiguous:?} modified TASK.md"
    );
    assert_eq!(untouched(root), before);
    assert_eq!(rejected.status.code(), Some(2));
    assert!(rejected.stdout.is_empty());
    let diagnostic = String::from_utf8(rejected.stderr).unwrap();
    assert!(
        diagnostic.contains("--next needs a value") && diagnostic.contains("--next="),
        "{diagnostic}"
    );

    let explicit = [prefix, &["--next=--lang=zh"], suffix].concat();
    run(root, &explicit, false, 0);
    let card = fs::read(&path).unwrap();
    let expected = concat!(
        "# sample\n\n- 类型：general\n- 当前状态：待评审\n- 下一步：--lang=zh\n",
        "- 父任务：\n- 主领域：\n- 关联领域：\n- 仓库：\n- 任务副本：\n\n",
        "- owner: 英文 owner\n## 目标\n\n## 范围与授权\n\n## 本轮工作\n\n",
        "## 关键决策\n\n## 验收与证据\n\n## 相关材料\n"
    );
    assert_eq!(card, expected.as_bytes());
    let saved = untouched(root);
    assert!(
        saved.0.keys().eq(before.0.keys()),
        "unexpected files after update"
    );
    let task = json!({"id":"sample","kind":"general","title":"sample","path":"task/sample/TASK.md",
        "status":"review","owner":"英文 owner","next":"--lang=zh"});
    for args in [&["task", "list"][..], &["task", "show", "sample"]] {
        let mut previous = None;
        for (lang, label) in [("en", "[review]"), ("zh", "[待评审]")] {
            let mut command = [&["--lang", lang][..], args].concat();
            let text = run(root, &command, false, 0);
            if args[1] == "list" {
                assert!(
                    text.contains(label)
                        && text.contains("英文 owner")
                        && text.contains("--lang=zh"),
                    "{text}"
                );
            } else {
                assert_eq!(text.as_bytes(), card);
            }
            assert_eq!(untouched(root), saved);
            command.push("--json");
            let raw = run(root, &command, false, 0);
            let data: Value = serde_json::from_str(&raw).unwrap();
            assert_eq!(data["schemaVersion"], 2);
            assert_eq!(data["version"], expected_version());
            assert_eq!(data["workspaceId"], "studio");
            assert_eq!(data["workspace"], "Studio");
            assert_eq!(data["root"], root.to_str().unwrap());
            let result = &data["result"];
            if args[1] == "list" {
                assert_eq!(result, &json!([task]));
            } else {
                assert_eq!(result["schemaVersion"], 2);
                assert_eq!(result["root"], data["root"]);
                assert_eq!(result["task"], task);
                assert_eq!(result["revision"], reviewed);
                assert_ne!(result["revision"], initial["result"]["revision"]);
                assert_eq!(result["body"].as_str().unwrap().as_bytes(), card);
            }
            if let Some(english) = &previous {
                assert_eq!(&raw, english, "{args:?} JSON changed with UI language");
            } else {
                previous = Some(raw);
            }
            assert_eq!(untouched(root), saved);
        }
    }
    assert_eq!(fs::read(path).unwrap(), card);
}

#[path = "public.rs"]
mod public;

#[path = "management.rs"]
mod management;

#[path = "check.rs"]
mod check;

#[path = "init.rs"]
mod init;

#[test]
fn real_task_names_guard_reads_and_writes_in_both_areas() {
    for (slot, alias, pattern) in [
        ("task", "TASK", "TA?K"),
        ("task/draft", "task/DRAFT", "DRAF?"),
        ("task/draft/TASK.md", "task/draft/task.md", "task.m?"),
        ("archive", "ARCHIVE", "ARCHIV?"),
        ("archive/past", "archive/PAST", "PAS?"),
        ("archive/past/TASK.md", "archive/past/task.md", "task.m?"),
    ] {
        let (f, a, _) = copies();
        fs::rename(a.join(slot), a.join(alias)).unwrap();
        put(
            &a,
            "workspace-kit.local.json",
            json!({"exclude":[pattern]}).to_string(),
        );
        if !a.join(slot).exists() {
            // A different physical destination remains usable.
            if slot == "archive" || slot == "task" {
                let kept = snapshot(&a.join(alias));
                query(
                    &a,
                    if slot == "archive" {
                        WRITES[2]
                    } else {
                        WRITES[3]
                    },
                );
                assert_eq!(snapshot(&a.join(alias)), kept);
            }
            continue;
        }
        let mut requests: Vec<&[&str]> = if slot.starts_with("archive") {
            vec![&["task", "show", "past", "--archived"], WRITES[3]]
        } else {
            vec![
                &["task", "show", "draft"],
                &["task", "show", "draft", "--handoff"],
                &["task", "update", "draft", "--owner=Lin", "--dry-run"],
                WRITES[1],
                WRITES[2],
            ]
        };
        if slot == "task" || slot == "archive" {
            requests.push(WRITES[0]);
            requests.push(if slot == "archive" {
                WRITES[2]
            } else {
                WRITES[3]
            });
        }
        let before = snapshot(&f.0);
        let listed = query(
            &a,
            if slot.starts_with("archive") {
                &["task", "list", "--archived"]
            } else {
                &["task", "list"]
            },
        );
        assert_eq!(listed["result"], json!([]));
        assert_eq!(listed["incomplete"], true);
        for args in requests {
            let diagnostic = run(&a, args, true, 1);
            assert!(
                !diagnostic.contains("Draft") && !diagnostic.contains(alias),
                "{diagnostic}"
            );
            assert_eq!(before, snapshot(&f.0), "{slot} {args:?}");
        }
    }
}

// Force EPIPE even if another concurrent child still holds a copy of the reader.
#[cfg(target_os = "macos")]
fn broken_stdout() -> std::process::Stdio {
    use std::{net::Shutdown, os::unix::net::UnixStream};
    let (writer, _reader) = UnixStream::pair().unwrap();
    writer.shutdown(Shutdown::Write).unwrap();
    std::os::fd::OwnedFd::from(writer).into()
}

#[cfg(not(target_os = "macos"))]
fn broken_stdout() -> std::process::Stdio {
    let (reader, writer) = io::pipe().unwrap();
    drop(reader);
    writer.into()
}

fn pipe_error(text: &str) -> bool {
    #[cfg(unix)]
    {
        text.contains("Broken pipe")
    }
    #[cfg(windows)]
    {
        text.contains("os error 109") || text.contains("os error 232")
    }
}
