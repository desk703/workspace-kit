//! Black-box tests through the same isolated executable as the query regressions.
use super::*;

#[test]
fn create_view_list_handoff_edit_archive_restore_edit() {
    let f = Fixture::new();
    let root = f.copy("team");
    let mut shared: Value =
        serde_json::from_slice(&fs::read(root.join("workspace-kit.json")).unwrap()).unwrap();
    shared["repositories"] = json!({"app":"example/app","kit":"example/kit"});
    shared["checks"] = json!({"unused":{"description":"never run","command":["ignored"]}});
    put(&root, "workspace-kit.json", shared.to_string());
    put(
        &root,
        "workspace-kit.local.json",
        r#"{"repositories":{"app":"../somewhere"},"exclude":["test[0-9]"]}"#,
    );
    let t = query(
        &root,
        &[
            "--lang",
            "zh",
            "task",
            "new",
            "item",
            "--kind",
            "dev",
            "--owner=Li",
            "--parent",
            "first-review",
            "--domain",
            "publishing",
            "--related=research",
            "--repos=app, kit",
            "--task-copies",
            "kit",
        ],
    );
    assert_eq!(
        t["result"],
        json!({"id":"item","kind":"dev","title":"item","status":"planned","owner":"Li","parentId":"first-review",
        "domain":"publishing","relatedDomains":["research"],"repositories":["app","kit"],"taskCopies":["kit"],"path":"task/item/TASK.md"})
    );
    let cwd = root.join("task/item/docs");
    fs::create_dir(&cwd).unwrap();
    let view = query(&cwd, &[]);
    assert_eq!(view["result"]["task"], t["result"]);
    let show = query(&cwd, &["task", "show"]);
    let rev = show["result"]["revision"].as_str().unwrap();
    assert_eq!(view["result"]["revision"], rev);
    let preview = query(
        &cwd,
        &[
            "task",
            "update",
            "--dry-run",
            "--next=Read",
            "--status=active",
            "--if-match",
            rev,
        ],
    );
    assert_eq!(preview["result"]["revision"], rev);
    assert!(
        preview["result"]["body"]
            .as_str()
            .unwrap()
            .contains("当前状态：进行中")
    );
    assert_eq!(show, query(&cwd, &["task", "show"]));
    let edit = query(
        &cwd,
        &[
            "task",
            "update",
            "--if-match",
            rev,
            "--next",
            "Read",
            "--status",
            "active",
        ],
    );
    assert!(edit["result"].get("body").is_none());
    let changed = edit["result"]["revision"].as_str().unwrap();
    assert_ne!(changed, rev);
    assert!(
        run(
            &cwd,
            &["task", "update", "--if-match", rev, "--owner=No"],
            true,
            1
        )
        .contains("stale")
    );
    assert_eq!(
        ids(&query(
            &root,
            &[
                "task",
                "list",
                "--domain=research",
                "--parent=first-review",
                "--status=active",
                "--kind=dev",
                "--query=item"
            ]
        )),
        ["item"]
    );
    let handoff = query(&cwd, &["task", "show", "--handoff"]);
    assert_eq!(handoff["result"]["task"]["next"], "Read");
    assert!(handoff["result"]["handoff"].is_array());
    run(&root, &["task", "archive", "item"], true, 1);
    let cleared = query(
        &cwd,
        &[
            "task",
            "update",
            "--if-match",
            changed,
            "--owner=",
            "--parent=",
            "--related=",
            "--domain=",
            "--task-copies=",
            "--repos=",
            "--next=",
        ],
    );
    assert_eq!(
        cleared["result"]["task"],
        json!({"id":"item","title":"item","kind":"dev","status":"active","path":"task/item/TASK.md"})
    );
    let rev = cleared["result"]["revision"].as_str().unwrap();
    put(&root, "task/item/local/.keep", [0, 255]);
    let archived = query(&root, &["task", "archive", "item"]);
    assert_eq!(archived["result"]["archived"], true);
    assert_eq!(archived["result"]["path"], "archive/item/TASK.md");
    assert_eq!(
        ids(&query(
            &root,
            &["task", "list", "--archived", "--query=item"]
        )),
        ["item"]
    );
    let active = ["task", "update", "item", "--next=No"];
    run(&root, &active, true, 1);
    run(
        &root.join("archive/item/docs"),
        &["task", "update", "--owner=No"],
        true,
        1,
    );
    run(&root, &["task", "new", "item"], true, 1);
    let frozen = query(&root, &["task", "show", "item", "--archived"]);
    assert_eq!(frozen["result"]["revision"], rev);
    assert_eq!(frozen["result"]["task"], archived["result"]);
    let restored = query(&root, &["task", "restore", "item"]);
    assert_eq!(restored["result"], cleared["result"]["task"]);
    let done = query(
        &cwd,
        &["task", "update", "--status=done", "--if-match", rev],
    );
    assert_eq!(done["result"]["task"]["status"], "done");
    assert_eq!(
        fs::read(root.join("task/item/local/.keep")).unwrap(),
        [0, 255]
    );
}

#[test]
fn classification_and_messages_follow_language_without_granting_scope() {
    let f = Fixture::new();
    let root = f.copy("minimal");
    for (lang, title, guide) in [("en", "## Goal", "# Task"), ("zh", "## 目标", "# 任务入口")]
    {
        let result = query(&root, &["task", "new", lang, "--lang", lang]);
        assert_eq!(result["result"]["kind"], "general");
        let dir = root.join("task").join(lang);
        assert!(
            fs::read_to_string(dir.join("TASK.md"))
                .unwrap()
                .contains(title)
        );
        assert!(
            fs::read_to_string(dir.join("AGENTS.md"))
                .unwrap()
                .starts_with(guide)
        );
        let warning = if lang == "zh" {
            "授权尚未确认"
        } else {
            "Authorization unconfirmed"
        };
        for data in [
            query(&dir, &["--lang", lang]),
            query(&dir, &["task", "show", "--handoff", "--lang", lang]),
        ] {
            let result = &data["result"];
            assert_eq!(result["authorization"], "");
            assert!(
                result["warnings"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|w| { w.as_str().is_some_and(|text| text.starts_with(warning)) }),
                "{data}"
            );
        }
    }
    let created = run(
        &root,
        &["task", "new", "example", "--kind=article", "--lang=zh"],
        false,
        0,
    );
    assert!(created.contains("[计划中] example · example (article)"));
    assert!(
        run(
            &root,
            &["task", "new", "bad", "--kind=../x", "--lang=zh"],
            true,
            1
        )
        .contains("任务分类")
    );
    assert!(
        run(&root, &["task", "update", "example", "--lang=zh"], true, 1).contains("指定一项修改")
    );
    assert!(
        run(&root, &["task", "archive", "example"], false, 0).contains("archive/example/TASK.md")
    );
    assert!(run(&root, &["task", "restore", "example"], false, 0).contains("task/example/TASK.md"));
}

#[test]
fn positional_ids_literals_repeated_flags_and_empty_values_are_distinct() {
    let f = Fixture::new();
    let root = f.copy("team");
    let cwd = root.join("task/first-review/docs");
    for args in [
        &["task", "new"][..],
        &["task", "archive"],
        &["task", "restore"],
        &["task", "new", "item", "--kind="],
        &["task", "new", "item", "--template=dev"],
        &["task", "new", "item", "--status=review"],
        &["task", "new", "item", "--next=No"],
        &["task", "templates", "--kind=dev"],
        &["task", "archive", "first-review", "--if-match=abc"],
        &["task", "update", "--authorization=Publish"],
        &["task", "update", "--kind=debug"],
        &["task", "update", "--dry-run=no"],
        &["task", "update", "--if-match="],
        &["task", "update", "--owner"],
    ] {
        run(&cwd, args, true, 2);
    }
    for flag in [
        "--status=",
        "--status=计划中",
        "--domain=absent",
        "--related=unknown",
        "--parent=first-review",
        "--repos=unknown",
        "--task-copies=x",
    ] {
        run(&cwd, &["task", "update", flag], true, 1);
    }
    let old = query(&cwd, &["task", "show"]);
    let rev = old["result"]["revision"].as_str().unwrap();
    run(
        &cwd,
        &[
            "task",
            "update",
            "",
            "-dry-run=1",
            "--owner=A",
            "--owner=",
            "--next",
            "--help",
            "--if-match=",
            "--if-match",
            rev,
        ],
        true,
        2,
    );
    assert_eq!(old, query(&cwd, &["task", "show"]));

    run(
        &cwd,
        &[
            "task",
            "update",
            "--dry-run=false",
            "--owner",
            "--dry-run",
            "--next",
            "--lang=zh",
        ],
        true,
        2,
    );
    assert_eq!(old, query(&cwd, &["task", "show"]));

    let p = query(
        &cwd,
        &[
            "task",
            "update",
            "",
            "-dry-run=1",
            "--owner=A",
            "--owner=",
            "--next=--help",
            "--if-match=",
            "--if-match",
            rev,
        ],
    );
    assert_eq!(p["result"]["task"]["next"], "--help");
    assert!(p["result"]["task"].get("owner").is_none());
    assert_eq!(old, query(&cwd, &["task", "show"]));
    let saved = query(
        &cwd,
        &[
            "task",
            "update",
            "--dry-run=false",
            "--owner=--dry-run",
            "--next=--lang=zh",
        ],
    );
    assert_eq!(saved["result"]["task"]["owner"], "--dry-run");
    assert_eq!(saved["result"]["task"]["next"], "--lang=zh");
    assert_eq!(
        saved["result"]["task"],
        query(&cwd, &["task", "show"])["result"]["task"]
    );
}

#[test]
fn failed_write_and_move_diagnostics_leave_the_task_and_locks_intact() {
    let f = Fixture::new();
    let root = f.copy("minimal");
    query(&root, &["task", "new", "test-task"]);
    let path = "task/test-task";
    let card = root.join(path).join("TASK.md");
    let before = fs::read(&card).unwrap();
    for name in ["HEAD", "gitdir", "commondir"] {
        put(&root, &format!("{path}/local/private/{name}"), "keep");
    }
    for lang in ["zh", "en"] {
        let msg = run(
            &root,
            &["task", "archive", "test-task", "--lang", lang],
            true,
            1,
        );
        assert!(msg.contains("Git") && msg.contains("local/private"));
    }
    put(&root, "task/test-task/.wk-update.lock", "writer");
    run(
        &root,
        &["task", "update", "test-task", "--next=No"],
        true,
        1,
    );
    assert_eq!(
        fs::read_to_string(root.join(path).join(".wk-update.lock")).unwrap(),
        "writer"
    );
    assert!(!root.join(".wk-write.lock").exists());
    assert!(!root.join("archive/test-task").exists());
    assert_eq!(fs::read(card).unwrap(), before);
}

#[test]
fn global_help_cannot_be_cancelled_by_a_trailing_task_option() {
    let f = Fixture::new();
    let root = f.copy("minimal");
    let help = run(
        &root,
        &["--help", "task", "new", "unwanted", "--help=false"],
        false,
        0,
    );
    assert!(help.contains("task new"));
    assert!(!root.join("task/unwanted").exists());
    let item = query(
        &root,
        &[
            "task",
            "new",
            "one",
            "--root=",
            "--root=.",
            "--kind=",
            "--kind=general",
        ],
    );
    assert_eq!(item["result"]["id"], "one");
}
