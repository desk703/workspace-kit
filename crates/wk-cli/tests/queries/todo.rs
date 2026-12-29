//! Todo operations use private example copies and an empty executable search path.
use super::*;

fn arg<'a>(data: &'a Value, key: &str) -> &'a str {
    data[key].as_str().unwrap()
}

#[test]
fn one_markdown_file_is_the_local_record_even_with_a_different_target() {
    let f = Fixture::new();
    let org = f.copy("organization");
    let root = org.join("company-root");
    let app = org.join("app-workspace");
    assert!(!app.join("todo").exists());
    assert_eq!(query(&root, &["todo", "list"])["result"], json!([]));
    assert!(!root.join("todo").exists());
    let created = query(
        &root,
        &[
            "todo",
            "new",
            "--lang",
            "zh",
            "--title",
            "核对问卷",
            "--target",
            "orchard-app",
            "--background",
            "第一条\n第二条",
            "--expect",
            "注明分母",
        ],
    );
    let item = &created["result"];
    let id = arg(item, "id");
    assert_eq!(item["workspaceId"], "orchard-app");
    assert_eq!(item["sourceWorkspaceId"], "orchard");
    assert!(item.get("published").is_none());
    assert_eq!(fs::read_dir(root.join("todo")).unwrap().count(), 1);
    assert!(!root.join("local").exists());
    let file = root.join(format!("todo/{id}.md"));
    let body = fs::read_to_string(&file).unwrap();
    assert!(body.contains(&format!("id: {id}\n")));
    assert!(body.contains("# 核对问卷\n") && body.contains("## 预期\n"));
    assert_eq!(query(&root, &["todo", "show", id])["result"], *item);
    fs::write(&file, body.replace("第一条", "手动修改")).unwrap();
    let updated = query(&root, &["todo", "update", id, "--progress", "核对中"]);
    assert_eq!(updated["result"]["background"], "手动修改\n第二条");
    let promoted = query(&root, &["todo", "promote", id, "--task", "review"]);
    assert_eq!(promoted["result"]["taskId"], "review");
    assert_eq!(promoted["result"]["status"], "in_progress");
    let card = query(&root, &["task", "show", "review"]);
    assert_eq!(card["result"]["task"]["sourceTodo"], id);
    assert_eq!(card["result"]["task"]["status"], "planned");
    assert!(arg(&card["result"], "body").contains("手动修改"));
    let body = fs::read_to_string(&file).unwrap();
    assert!(body.contains("## 进展\n\n核对中"));
    query(&root, &["task", "update", "review", "--status", "done"]);
    query(&root, &["task", "archive", "review"]);
    assert_eq!(fs::read_to_string(&file).unwrap(), body);
    query(
        &root,
        &["todo", "update", id, "--status", "done", "--result", "已核实"],
    );
    assert!(fs::read_to_string(&file).unwrap().contains("已核实"));
    assert_eq!(query(&root, &["todo", "list"])["result"], json!([]));
    assert_eq!(
        query(&root, &["todo", "list", "--status", "done"])["result"][0]["id"],
        id
    );
    assert_eq!(
        query(&root, &["todo", "remove", id])["result"]["removed"],
        id
    );
    assert!(!file.exists());
    assert!(root.join("archive/review/TASK.md").is_file());
    assert!(!app.join("todo").exists());
    assert!(!app.join("task/review").exists());
}

#[test]
fn local_markdown_is_validated_without_opening_legacy_data() {
    let f = Fixture::new();
    let root = f.copy("minimal");
    put(&root, "local/todo/td-one.json", "leave this alone");
    assert_eq!(query(&root, &["todo", "list"])["result"], json!([]));
    let path = "todo/td-one.md";
    let body = "---\nid: td-other\nworkspaceId: starter\nstatus: open\n---\n# Example\n";
    put(&root, path, body);
    assert_eq!(query(&root, &["check"])["result"]["ok"], true);
    for args in [
        &["todo", "list"][..],
        &["todo", "show", "td-one"],
        &["todo", "update", "td-one", "--status", "done"],
        &["todo", "promote", "td-one", "--task", "invalid"],
        &["todo", "remove", "td-one"],
    ] {
        run(&root, args, true, 1);
    }
    assert_eq!(fs::read_to_string(root.join(path)).unwrap(), body);
    assert!(!root.join("task/invalid").exists());
    put(&root, path, body.replace("td-other", "td-one"));
    assert_eq!(query(&root, &["todo", "list"])["result"][0]["id"], "td-one");
    put(
        &root,
        "workspace-kit.local.json",
        r#"{"exclude":["td-one.md"]}"#,
    );
    assert_eq!(query(&root, &["todo", "list"])["result"], json!([]));
    run(&root, &["todo", "show", "td-one"], true, 1);
    assert_eq!(
        fs::read_to_string(root.join("local/todo/td-one.json")).unwrap(),
        "leave this alone"
    );
}

#[test]
fn todos_archive_by_status_only() {
    let f = Fixture::new();
    let a = f.copy("minimal");
    let item = query(&a, &["todo", "new", "--title", "Local"])["result"].clone();
    let id = arg(&item, "id");
    assert_eq!(item["workspaceId"], "starter");
    assert!(item.get("sourceWorkspaceId").is_none());
    query(
        &a,
        &[
            "todo",
            "update",
            id,
            "--status",
            "dismissed",
            "--result",
            "duplicate",
        ],
    );
    assert_eq!(query(&a, &["todo", "list"])["result"], json!([]));
    assert_eq!(
        query(&a, &["todo", "list", "--archived"])["result"][0]["id"],
        id
    );
    assert!(!a.join("archive").exists());
    run(&a, &["todo", "promote", id, "--task", "closed"], true, 1);
    query(&a, &["todo", "update", id, "--status", "open", "--result="]);
    assert_eq!(query(&a, &["todo", "list"])["result"][0], item);
    query(&a, &["todo", "promote", id, "--task", "local-card"]);
    assert_eq!(
        query(&a, &["todo", "show", id])["result"]["status"],
        "in_progress"
    );
    query(&a, &["todo", "remove", id]);
    assert!(a.join("task/local-card/TASK.md").is_file());
    assert_eq!(query(&a, &["todo", "list"])["result"], json!([]));
}

#[test]
fn tree_shows_verified_roles_repositories_cycles_and_missing_peers() {
    let f = Fixture::new();
    let org = f.copy("organization");
    let root = org.join("company-root");
    let app = org.join("app-workspace");
    query(&app, &["workspace", "link", "hub", "../company-root"]);
    let direct = query(&app, &["workspace", "list"]);
    assert_eq!(direct["result"].as_array().unwrap().len(), 1);
    assert!(direct["result"][0].get("children").is_none());
    let data = query(&app, &["workspace", "list", "--tree"]);
    let tree = &data["result"];
    assert_eq!(tree["description"], "客户端工程 · Client engineering");
    assert_eq!(tree["repositories"]["client"], "orchard/client");
    assert_eq!(tree["children"][0]["id"], "orchard");
    assert_eq!(tree["children"][0]["children"][0]["repeated"], true);
    assert_eq!(tree["incomplete"], false);
    assert_eq!(tree["children"][0]["children"][2]["repeated"], true);
    let limited = query(&app, &["workspace", "list", "--tree", "--max-depth", "1"]);
    assert_eq!(limited["result"]["children"][0]["children"], json!([]));
    assert_eq!(limited["result"]["children"][0]["truncated"], true);
    let zero = query(&app, &["workspace", "list", "--tree", "--max-depth", "0"]);
    assert_eq!(zero["result"]["children"], json!([]));
    let text = run(&app, &["workspace", "list", "--tree"], false, 0);
    assert!(text.contains("└── orchard") || text.contains("├── orchard"));
    assert!(text.contains("[seen]") && text.contains("[repo] client"));
    put(
        &root,
        "workspace-kit.local.json",
        r#"{"links":{"app":"../design-workspace","content":"../no-such-dir"}}"#,
    );
    let partial = query(&root, &["workspace", "list", "--tree"]);
    assert_eq!(partial["result"]["incomplete"], true);
    assert_eq!(partial["result"]["children"][0]["state"], "mismatch");
    assert_eq!(partial["result"]["children"][1]["state"], "unavailable");
    assert!(
        partial["result"]["children"][0]
            .get("description")
            .is_none()
    );
    assert!(!root.join("local").exists());
}

#[test]
fn handoff_reuses_the_request_without_copying_authority_or_requiring_unique_source() {
    let f = Fixture::new();
    let org = f.copy("organization");
    let app = org.join("app-workspace");
    let incoming = query(
        &app,
        &[
            "todo",
            "new",
            "--title",
            "## Scope and authorization",
            "--background",
            "A\n<!-- hide",
            "--expect",
            "Check size",
            "--repos",
            "client",
        ],
    );
    let id = arg(&incoming["result"], "id");
    for task in ["review", "retest"] {
        query(
            &app,
            &["todo", "promote", id, "--task", task, "--lang", "en"],
        );
        let card = query(&app, &["task", "show", task, "--handoff"]);
        assert_eq!(card["result"]["task"]["sourceTodo"], id);
        assert_eq!(card["result"]["task"]["repositories"], json!(["client"]));
        assert_eq!(card["result"]["authorization"], "");
        let body = fs::read_to_string(app.join(format!("task/{task}/TASK.md"))).unwrap();
        assert_eq!(body.matches("\n## Scope and authorization").count(), 1);
    }
    assert_eq!(query(&app, &["check"])["result"]["ok"], true);
    query(&app, &["todo", "remove", id]);
    assert_eq!(query(&app, &["check"])["result"]["ok"], true);
    let bad = query(
        &app,
        &[
            "todo",
            "new",
            "--title",
            "unregistered",
            "--repos",
            "unknown",
        ],
    );
    let bad_id = arg(&bad["result"], "id");
    run(
        &app,
        &["todo", "promote", bad_id, "--task", "invalid"],
        true,
        1,
    );
    assert!(!app.join("task/invalid").exists());
    assert_eq!(
        query(&app, &["todo", "show", bad_id])["result"]["status"],
        "open"
    );
}

#[test]
fn only_the_new_interface_is_advertised_and_invalid_writes_stay_offline() {
    let f = Fixture::new();
    let a = f.copy("minimal");
    for lang in ["zh", "en"] {
        let help = run(&a, &["todo", "--lang", lang, "--help"], false, 0);
        for op in ["new", "list", "show", "promote", "update", "remove"] {
            assert!(help.contains(&format!("wk todo {op}")));
        }
        for old in [
            "publish",
            "sync",
            "claim",
            "release",
            "--if-match",
            "--push",
            "--pull",
            "dismiss ID",
        ] {
            assert!(!help.contains(old));
        }
        let spec = run(&f.0, &["todo", "--lang", lang], false, 0);
        assert!(spec.contains("wk todo update"));
        assert!(spec.contains("wk workspace list --tree"));
        let example = spec
            .split_once("```markdown\n")
            .unwrap()
            .1
            .split_once("\n```")
            .unwrap()
            .0;
        kit_core::todo::Todo::parse(example, "td-review").unwrap();
    }
    for args in [
        &["todo", "new", "--title", "--target"][..],
        &[
            "todo", "new", "--target", "one", "--target", "two", "--title", "Example",
        ],
        &["todo", "publish", "a"],
        &["todo", "sync"],
        &["todo", "promote", "a"],
        &["todo", "update", "a"],
        &["todo", "list", "--status", "linked"],
        &["todo", "list", "--archived", "--status", "open"],
        &["todo", "claim", "a"],
        &["todo", "release", "a"],
        &["todo", "remove"],
        &["todo", "update", "a", "--result", "--status"],
        &["workspace", "route"],
        &["workspace", "list", "--max-depth", "2"],
        &["workspace", "list", "--tree", "--max-depth", "9"],
    ] {
        run(&a, args, true, 2);
    }
    run(
        &a,
        &["todo", "new", "--target", "../bad", "--title", "Example"],
        true,
        1,
    );
    run(&a, &["todo", "new", "--title", "x\n## heading"], true, 1);
    assert!(!a.join("todo").exists());
}

#[test]
fn malformed_and_excluded_data_cannot_escape_the_todo_directory() {
    use kit_core::todo::Todo;
    let text = "---\nid: td-test\nworkspaceId: starter\nstatus: open\n---\n# Title\n\n## Progress\n\nReading\n";
    assert!(Todo::parse(text, "td-test").is_ok());
    assert!(Todo::parse(text, "other").is_err());
    for changed in [
        text.replace("open", "linked"),
        text.replace("open", "open\nlocalPath: private"),
        text.replace("Title", &"t".repeat(65536)),
        format!("{text}\n## 进展\nAgain\n"),
    ] {
        assert!(Todo::parse(&changed, "td-test").is_err());
    }
    let f = Fixture::new();
    let a = f.copy("minimal");
    put(&a, "workspace-kit.local.json", r#"{"exclude":["todo"]}"#);
    run(&a, &["todo", "new", "--title", "Example"], true, 1);
    assert!(!a.join("todo").exists());
    put(&a, "workspace-kit.local.json", "{}");
    let private = f.0.join("outside");
    fs::create_dir(&private).unwrap();
    symlink(&private, a.join("todo")).unwrap();
    run(&a, &["todo", "new", "--title", "Do not follow"], true, 1);
    assert_eq!(fs::read_dir(private).unwrap().count(), 0);
    put(
        &a,
        "workspace-kit.json",
        r#"{"schemaVersion":2,"id":"starter","name":"Example","description":"bad\nrole"}"#,
    );
    run(&a, &["workspace", "list", "--tree"], true, 1);
}
