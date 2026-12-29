//! Drive init and the task lifecycle with a real executable and no tools on PATH.
use super::*;

const INIT: &[&str] = &["workspace", "init"];

fn fresh_read(root: &Path, args: &[&str]) -> Value {
    let before = untouched(root);
    let actual = query(root, args);
    assert_eq!(before, untouched(root));
    // Reopen after every transition through a separate, clean process.
    assert_eq!(query(root, args), actual);
    assert_eq!(before, untouched(root));
    actual
}

#[test]
fn fresh_start_through_parent_child_preview_archive_restore_and_next_edit() {
    let f = Fixture::new();
    let w = &f.0;
    assert!(fs::read_dir(w).unwrap().next().is_none());
    run(w, &[], false, 1);
    let init = query(w, &["workspace", "init", "--name", "Group"]);
    let id = init["workspaceId"].as_str().unwrap();
    assert_eq!(id.len(), 29);
    assert!(
        id.strip_prefix("ws-")
            .unwrap()
            .bytes()
            .all(|b| b.is_ascii_lowercase() || (b'2'..=b'7').contains(&b))
    );
    assert_eq!(
        init,
        json!({"schemaVersion":2, "version":expected_version(),"root":w,"workspace":"Group","workspaceId":id,
        "result":{"scope":"workspace","location":".","rules":["AGENTS.md"],"entries":["context/"],
        "commands":["wk task list","wk repo list","wk workspace list","wk check","wk check list","wk find","wk workspace","wk context","wk domain","wk skill","wk tool","wk task","wk repo","wk todo"]}})
    );
    assert_eq!(fresh_read(w, &[]), init);
    let marker = fs::read(w.join("workspace-kit.json")).unwrap();
    assert_eq!(
        serde_json::from_slice::<Value>(&marker).unwrap(),
        json!({"id":id,"name":"Group","schemaVersion":2})
    );
    let reject = |cwd: &Path, args: &[&str]| {
        let before = snapshot(w);
        run(cwd, args, true, 1);
        assert_eq!(before, snapshot(w), "{args:?}");
    };
    reject(w, &["workspace", "init", "--id", "other"]);
    query(w, &["task", "new", "root", "--kind", "dev"]);
    let child = query(
        w,
        &[
            "task", "new", "child", "--kind", "research", "--parent", "root",
        ],
    );
    assert_eq!(child["result"]["path"], "task/child/TASK.md");
    assert_eq!(child["result"]["parentId"], "root");
    reject(w, &["task", "show"]);
    let list = query(
        w,
        &["task", "list", "--parent", "root", "--kind", "research"],
    );
    assert_eq!(list["result"], json!([child["result"]]));
    reject(w, &["task", "update", "root", "--parent", "child"]);
    let docs = w.join("task/child/docs");
    fs::create_dir(&docs).unwrap();
    let v = query(&docs, &[]);
    assert_eq!(v["result"]["task"], child["result"]);
    let rev = v["result"]["revision"].as_str().unwrap();
    assert_eq!(rev.len(), 64);
    let before = untouched(w);
    let edit = &[
        "task",
        "update",
        "--status",
        "active",
        "--next",
        "Follow up",
    ][..];
    let preview = query(&docs, &[edit, &["--dry-run"]].concat());
    let body = preview["result"]["body"].as_str().unwrap();
    assert!(body.contains("Follow up"));
    assert_eq!(preview["result"]["revision"], rev);
    assert_eq!(query(&docs, &[]), v);
    assert_eq!(before, untouched(w));
    let saved = query(&docs, &[edit, &["--if-match", rev]].concat());
    assert_ne!(saved["result"]["revision"], rev);
    assert_eq!(
        fs::read(w.join("task/child/TASK.md")).unwrap(),
        body.as_bytes()
    );
    reject(
        &docs,
        &["task", "update", "--status", "done", "--if-match", rev],
    );
    let summary = query(&docs, &["task", "show", "--handoff"]);
    assert_eq!(summary["result"]["task"]["next"], "Follow up");
    assert!(summary["result"].get("body").is_none());
    assert!(!summary["result"]["handoff"].as_array().unwrap().is_empty());

    put(w, "task/root/docs/result.md", "verified build 42");
    put(w, "task/root/local/material", [0, 255, 1]);
    let parent = w.join("task/root");
    let card = parent.join("TASK.md");
    let text = fs::read_to_string(&card).unwrap() + "\n[Evidence](docs/result.md)\n";
    fs::write(&card, text).unwrap();
    let hand = query(w, &["task", "show", "root", "--handoff"]);
    query(
        w,
        &[
            "task",
            "update",
            "root",
            "--status",
            "done",
            "--next",
            "",
            "--if-match",
            hand["result"]["revision"].as_str().unwrap(),
        ],
    );
    let before = snapshot(&parent);
    let done = fs::read_to_string(&card).unwrap();
    query(w, &["task", "archive", "root"]);
    assert!(!parent.exists());
    reject(w, &["task", "new", "root"]);
    reject(w, &["task", "update", "root", "--status", "active"]);
    let archived = fresh_read(w, &["task", "show", "root", "--archived"]);
    assert_eq!(archived["result"]["task"]["archived"], true);
    assert_eq!(archived["result"]["task"]["status"], "done");
    assert_eq!(archived["result"]["body"], done);
    assert!(done.contains("docs/result.md"));
    assert_eq!(
        fs::read_to_string(w.join("archive/root/docs/result.md")).unwrap(),
        "verified build 42"
    );
    assert_eq!(
        fs::read(w.join("archive/root/local/material")).unwrap(),
        [0, 255, 1]
    );
    query(
        w,
        &[
            "task",
            "update",
            "child",
            "--next",
            "Continue independently",
        ],
    );
    assert_eq!(
        ids(&fresh_read(w, &["task", "list", "--archived"])),
        ["root"]
    );
    query(w, &["task", "restore", "root"]);
    assert_eq!(snapshot(&parent), before);
    let rev = archived["result"]["revision"].as_str().unwrap();
    query(
        w,
        &[
            "task",
            "update",
            "root",
            "--status",
            "active",
            "--if-match",
            rev,
        ],
    );
    let active = fresh_read(w, &["task", "show", "root"]);
    assert_eq!(active["result"]["task"]["status"], "active");
    assert_ne!(active["result"]["revision"], rev);
    assert_eq!(active["result"]["body"], fs::read_to_string(&card).unwrap());
    assert_eq!(
        fs::read(parent.join("local/material")).unwrap(),
        [0, 255, 1]
    );
    assert_eq!(fs::read(w.join("workspace-kit.json")).unwrap(), marker);
}

#[test]
fn usage_errors_and_help_cannot_initialize_either_copy() {
    let f = Fixture::new();
    let w = &f.0;
    for path in ["A", "B", "--help", "--json", "--dry-run"] {
        fs::create_dir(w.join(path)).unwrap();
    }
    let before = untouched(w);
    for lang in ["en", "zh"] {
        let check = |args: &[&str], code| {
            let msg = run(w, &[&["--lang", lang][..], args].concat(), false, code);
            assert_eq!(before, untouched(w), "{args:?}");
            msg
        };
        for args in [
            &["--help"][..],
            &["workspace", "init", "-h"],
            &["workspace", "init", "--root", "A", "--help"],
        ] {
            let text = check(args, 0);
            assert!(text.contains("wk workspace init [--name NAME] [--id ID]"));
            if args.len() > 1 {
                for key in [
                    "--root",
                    "--json",
                    "--lang",
                    "--name=--help",
                    if lang == "zh" {
                        "稳定 ID"
                    } else {
                        "stable ID"
                    },
                ] {
                    assert!(text.contains(key), "{text}");
                }
            }
        }
        for name in ["--name", "-name", "--id", "-id", "--root", "-root"] {
            for value in [
                "--",
                "--help",
                "-h",
                "--root=B",
                "--json",
                "--lang=en",
                "　--dry-run  ",
            ] {
                let msg = check(&["workspace", "init", name, value], 2);
                assert!(
                    msg.contains(if lang == "zh" {
                        "缺少值"
                    } else {
                        "needs a value"
                    }),
                    "{msg}"
                );
            }
        }
        for args in [
            &["--root", "A", "workspace", "init", "-root=B"][..],
            &["--root=", "--root=A", "workspace", "init"],
            &["workspace", "init", "--root=", "-root=A"],
            &["workspace", "init", "--root=A", "--root=", "--root=A"],
            &["workspace", "init", "--id=dev", "-id", "other"],
            &["workspace", "init", "--id=dev", "-id=", "--id=dev"],
            &["workspace", "init", "-h", "--help=0"],
            &["workspace", "init", "--", "--json"],
            &["workspace", "init", "workspace", "init"],
            &["workspace", "init", "--id="],
            &["workspace", "init", "--name"],
            &["workspace", "init", "--dry-run"],
            &["workspace", "init", "--if-match=x"],
            &["--root", "--help", "workspace", "init"],
        ] {
            check(args, 2);
        }
    }
    let data = query(
        w,
        &[
            "--root=--help",
            "workspace",
            "init",
            "-root=--help",
            "--id=a",
            "-id",
            "a",
            "--name",
            "Old",
            "--name=--help",
        ],
    );
    assert_eq!(data["workspace"], "--help");
    assert_eq!(data["workspaceId"], "a");
    assert_eq!(data["root"], json!(w.join("--help")));
    assert!(!w.join("workspace-kit.json").exists());
}

#[test]
fn existing_guides_local_material_and_nonempty_context_are_preserved() {
    let f = Fixture::new();
    let w = &f.0;
    for (name, content) in [
        ("README.md", "legacy"),
        ("AGENTS.md", "keep\r\n"),
        (".gitignore", "my-rules"),
        ("context/original", "old"),
        ("local/private", "untouched"),
        (
            "workspace-kit.local.json",
            r#"{"exclude":[".gitkeep","private"]}"#,
        ),
    ] {
        put(w, name, content);
    }
    let before = snapshot(w);
    let v = query(
        w,
        &[
            "workspace",
            "init",
            "--id",
            "studio",
            "--name=",
            "--lang=zh",
        ],
    );
    assert_eq!(v["workspace"], w.file_name().unwrap().to_str().unwrap());
    let mut after = snapshot(w);
    after.remove(&w.join("workspace-kit.json")).unwrap();
    assert_eq!(before, after);
    let before = untouched(w);
    assert!(run(w, INIT, false, 1).contains("workspace-kit.json"));
    assert_eq!(before, untouched(w));
}

#[test]
fn links_locks_invalid_local_config_and_protected_outputs_fail_without_residue() {
    for name in [
        "AGENTS.md",
        ".gitignore",
        "workspace-kit.json",
        "context",
        "workspace-kit.local.json",
        ".wk-write.lock",
        ".wk-init.json",
    ] {
        for dangling in [true, false] {
            let f = Fixture::new();
            let w = f.0.join("empty");
            fs::create_dir(&w).unwrap();
            let target = f.0.join("outside");
            if !dangling {
                put(&f.0, "outside/original", "private");
            }
            symlink(&target, w.join(name)).unwrap();
            let saved = snapshot(&f.0);
            let msg = run(&w, INIT, true, 1);
            assert!(!msg.contains("private"), "{msg}");
            assert_eq!(saved, snapshot(&f.0), "{name}");
        }
    }
    for value in [
        "{",
        r#"{"exclude":["["]}"#,
        r#"{"extra":2}"#,
        r#"{"repositories":{"bad id":"x"}}"#,
    ] {
        let f = Fixture::new();
        put(&f.0, "workspace-kit.local.json", value);
        let before = untouched(&f.0);
        assert!(run(&f.0, INIT, true, 1).contains("workspace-kit.local.json"));
        assert_eq!(before, untouched(&f.0));
    }
    for protected in [
        "context",
        "AGENTS.md",
        ".gitignore",
        ".gitkeep",
        "workspace-kit.json",
        ".wk-write.lock",
        ".wk-init.json",
    ] {
        let f = Fixture::new();
        put(
            &f.0,
            "workspace-kit.local.json",
            json!({"exclude":[protected]}).to_string(),
        );
        let before = snapshot(&f.0);
        assert!(run(&f.0, INIT, true, 1).contains("excluded"));
        assert_eq!(before, snapshot(&f.0));
    }
}

#[test]
fn initialize_in_place_or_at_a_lexically_selected_root_without_discovery() {
    let f = Fixture::new();
    let w = &f.0;
    query(w, &["workspace", "init", "--id=outer"]);
    let outer = fs::read(w.join("workspace-kit.json")).unwrap();
    let a = w.join("A");
    let b = w.join("B");
    fs::create_dir(&a).unwrap();
    fs::create_dir_all(b.join("sub")).unwrap();
    symlink(b.join("sub"), a.join("via")).unwrap();
    let before = untouched(&b);
    let first = query(w, &["workspace", "init", "--root", "A/via/..", "--id=a"]);
    assert_eq!(first["root"], json!(a));
    assert_eq!(first["workspace"], "A");
    assert_eq!(before, untouched(&b));
    let before = untouched(&a);
    let second = query(&b, &["workspace", "init", "--id=b"]);
    assert_eq!(second["root"], json!(b));
    assert_eq!(before, untouched(&a));
    assert_eq!(fs::read(w.join("workspace-kit.json")).unwrap(), outer);
    let linked = query(w, &["--root", "A/via", "workspace", "init", "--id=c"]);
    assert_eq!(linked["root"], json!(b.join("sub")));
    assert_eq!(linked["workspace"], "via");
    let before = untouched(w);
    run(w, &["workspace", "init", "--root=missing"], false, 1);
    assert_eq!(before, untouched(w));
}

#[test]
fn misleading_pwd_with_a_link_and_parent_cannot_redirect_initialization() {
    let f = Fixture::new();
    let a = f.0.join("A");
    let b = f.0.join("B");
    fs::create_dir(&a).unwrap();
    fs::create_dir_all(b.join("inside")).unwrap();
    symlink(b.join("inside"), a.join("via")).unwrap();
    let before = untouched(&a);
    let result = Command::new(candidate())
        .env_clear()
        .env("PATH", "")
        .env("PWD", a.join("via/.."))
        .current_dir(&b)
        .args(["workspace", "init", "--json"])
        .output()
        .unwrap();
    assert!(result.status.success(), "{result:?}");
    let response: Value = serde_json::from_slice(&result.stdout).unwrap();
    assert_eq!(response["root"], json!(b));
    assert_eq!(before, untouched(&a));
    assert!(b.join("workspace-kit.json").is_file());
}

#[test]
fn name_aliases_obey_the_actual_volume_and_never_replace_an_existing_slot() {
    for name in [
        "WORKSPACE-KIT.JSON",
        "CONTEXT",
        "agents.md",
        ".GITIGNORE",
        ".WK-WRITE.LOCK",
    ] {
        let f = Fixture::new();
        let w = &f.0;
        put(w, name, "prior");
        let alias = w.join(name.to_ascii_lowercase()).exists()
            && w.join(name.to_ascii_uppercase()).exists();
        let saved = snapshot(w);
        let rejected = alias && !matches!(name, "agents.md" | ".GITIGNORE");
        run(w, INIT, true, if rejected { 1 } else { 0 });
        let after = snapshot(w);
        if rejected {
            assert_eq!(saved, after);
        } else {
            assert_eq!(after[&w.join(name)], saved[&w.join(name)]);
            assert!(w.join("context/.gitkeep").is_file());
            assert_eq!(query(w, &[])["result"]["scope"], "workspace");
        }
    }
}

#[test]
fn initialization_delivery_failure_distinguishes_help_from_a_published_root() {
    for lang in ["zh", "en"] {
        let f = Fixture::new();
        let w = &f.0;
        for help in [true, false] {
            let mut cmd = Command::new(candidate());
            cmd.env_clear()
                .env("PATH", "")
                .env("WK_LANG", lang)
                .current_dir(w)
                .args(["workspace", "init", "--name=private-name", "--json"])
                .stdout(broken_stdout());
            if help {
                cmd.arg("--help");
            }
            let result = cmd.output().unwrap();
            let msg = String::from_utf8(result.stderr).unwrap();
            assert_eq!(result.status.code(), Some(1));
            assert!(pipe_error(&msg) && !msg.contains("private-name"), "{msg}");
            for word in if lang == "zh" {
                ["工作区已初始化", "重新读取工作区"]
            } else {
                ["Workspace initialized", "Reopen the workspace"]
            } {
                assert_eq!(msg.contains(word), !help, "{msg}");
            }
            if help {
                assert!(fs::read_dir(w).unwrap().next().is_none());
            } else {
                assert_eq!(query(w, &[])["workspace"], "private-name");
            }
        }
    }
}

#[test]
fn init_checks_the_existing_spelling_without_folding_exclusion_patterns() {
    for (slot, alias) in [
        ("context", "CONTEXT"),
        ("AGENTS.md", "agents.md"),
        (".gitignore", ".GITIGNORE"),
    ] {
        for existing in [slot, alias] {
            let f = Fixture::new();
            let w = &f.0;
            if slot == "context" {
                fs::create_dir(w.join(existing)).unwrap();
            } else {
                put(w, existing, "original");
            }
            let protected = existing == alias && w.join(slot).exists();
            put(
                w,
                "workspace-kit.local.json",
                json!({"exclude":[alias]}).to_string(),
            );
            let before = untouched(w);
            if protected {
                let message = run(w, INIT, true, 1);
                assert!(message.contains("excluded") && !message.contains(alias));
                assert_eq!(before, untouched(w));
            } else {
                query(w, INIT);
                assert!(w.join("context/.gitkeep").is_file());
                if existing == alias && slot == "context" {
                    assert!(!w.join(alias).join(".gitkeep").exists());
                }
            }
        }
    }
}
