//! Actual CLI processes, private copies of official examples and a throwaway
//! bare Git remote. No user checkout, credentials or network required.
use super::*;

fn git(path: &Path, args: &[&str]) -> String {
    let output = Command::new("git")
        .env_clear()
        .env("PATH", std::env::var_os("PATH").unwrap())
        .env("HOME", path)
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .current_dir(path)
        .args(args)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{args:?} {}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).unwrap()
}

fn make_store(f: &Fixture) -> PathBuf {
    git(
        &f.0,
        &["init", "--bare", "--quiet", "--template=", "store.git"],
    );
    f.0.join("store.git")
}

fn client(root: &Path, store: &Path, args: &[&str]) -> Command {
    let mut cmd = Command::new(candidate());
    cmd.current_dir(root)
        .env_clear()
        .env("PATH", std::env::var_os("PATH").unwrap())
        .env("HOME", store.parent().unwrap())
        .env("TMPDIR", store.parent().unwrap())
        .env("WK_TODO_STORE", store)
        .arg("--json")
        .arg("todo")
        .args(args);
    cmd
}

fn call(root: &Path, store: &Path, args: &[&str], exit: i32) -> Value {
    let result = client(root, store, args).output().unwrap();
    assert_eq!(
        result.status.code(),
        Some(exit),
        "{args:?}: {} {}",
        String::from_utf8_lossy(&result.stderr),
        String::from_utf8_lossy(&result.stdout)
    );
    if exit != 0 {
        assert!(result.stdout.is_empty());
        return Value::Null;
    }
    let mut value: Value = serde_json::from_slice(&result.stdout).unwrap();
    assert_eq!(value["schemaVersion"], 2);
    value["result"].take()
}
fn arg<'a>(data: &'a Value, key: &str) -> &'a str {
    data[key].as_str().unwrap()
}

#[test]
fn cross_workspace_roundtrip_private_card_and_archived_completion() {
    let f = Fixture::new();
    let a = f.copy("minimal");
    let b = f.copy("team");
    let store = make_store(&f);
    let draft = query(
        &a,
        &[
            "todo",
            "new",
            "--title",
            "核对问卷",
            "--expect",
            "说明分母",
            "--target",
            "team-zh",
        ],
    )["result"]
        .clone();
    assert_eq!(draft["syncState"], "local");
    let id = arg(&draft, "id");
    let rev = arg(&draft, "revision");
    let preview = call(&a, &store, &["publish", id, "--dry-run"], 0);
    assert_eq!(preview["path"], format!("team-zh/todo/{id}.md"));
    assert!(git(&store, &["for-each-ref"]).is_empty());
    call(
        &a,
        &store,
        &["publish", id, "--if-match", &"0".repeat(64)],
        1,
    );
    call(&a, &store, &["publish", id, "--if-match", rev], 0);
    call(&a, &store, &["publish", id, "--if-match", rev], 0);
    assert_eq!(
        git(&store, &["rev-list", "--count", "wk-todos"]).trim(),
        "1"
    );
    call(&a, &store, &["claim", id, "--if-match", rev], 1);
    let pulled = call(&b, &store, &["sync", "--pull"], 0);
    assert_eq!(pulled[0]["expect"], "说明分母");
    let claimed = call(
        &b,
        &store,
        &["claim", id, "--owner", "Ren", "--if-match", rev],
        0,
    );
    assert_eq!(claimed["heldHere"], true);
    let claim = arg(&claimed, "revision");
    call(
        &b,
        &store,
        &["promote", id, "--task", "first-review", "--if-match", claim],
        1,
    );
    let linked = call(
        &b,
        &store,
        &[
            "promote",
            id,
            "--task",
            "verify",
            "--if-match",
            claim,
            "--lang",
            "zh",
        ],
        0,
    );
    assert_eq!(linked["taskRef"], "verify");
    call(
        &b,
        &store,
        &["promote", id, "--task", "second", "--if-match", claim],
        1,
    );
    assert!(!b.join("task/second").exists());
    let card = query(&b, &["task", "show", "verify"]);
    assert_eq!(card["result"]["task"]["status"], "planned");
    assert_eq!(card["result"]["task"]["sourceTodo"], id);
    let body = arg(&card["result"], "body");
    assert!(body.contains("核对问卷") && body.contains("## 范围与授权\n\n"));
    call(&b, &store, &["sync", "--push", id], 1);
    put(
        &b,
        "task/verify/TASK.md",
        format!("{body}\nPrivate notes XYZ\n"),
    );
    query(&b, &["task", "update", "verify", "--status", "done"]);
    assert_eq!(
        query(&b, &["todo", "show", id])["result"]["syncState"],
        "pending"
    );
    query(&b, &["task", "archive", "verify"]);
    let offline = f.0.join("offline.git");
    fs::rename(&store, &offline).unwrap();
    call(
        &b,
        &store,
        &[
            "sync",
            "--push",
            id,
            "--result",
            "Checked",
            "--evidence",
            "report-3",
        ],
        1,
    );
    assert_eq!(
        query(&b, &["todo", "show", id])["result"]["pending"]["result"],
        "Checked"
    );
    fs::rename(&offline, &store).unwrap();
    call(&b, &store, &["sync", "--push", id], 0);
    let receipt = git(&store, &["rev-parse", "wk-todos"]);
    call(&b, &store, &["sync", "--push", id], 0);
    assert_eq!(git(&store, &["rev-parse", "wk-todos"]), receipt);
    let done = call(&a, &store, &["sync", "--pull"], 0);
    assert_eq!(done[0]["status"], "done");
    assert_eq!(done[0]["result"], "Checked");
    assert_eq!(done[0]["evidence"], "report-3");
    assert_eq!(done[0]["heldHere"], false);
    let path = arg(&preview, "path");
    assert_eq!(
        git(&store, &["ls-tree", "-r", "--name-only", "wk-todos"]).trim(),
        path
    );
    let shared = git(&store, &["show", &format!("wk-todos:{path}")]);
    assert!(
        !shared.contains("Private notes")
            && !shared.contains("范围与授权")
            && !shared.contains(&*b.to_string_lossy())
    );
}

#[test]
fn only_one_clone_can_claim_and_release() {
    use std::process::Stdio;
    let f = Fixture::new();
    let a = f.copy("minimal");
    let b = f.copy("team");
    put(
        &b,
        "workspace-kit.json",
        fs::read(a.join("workspace-kit.json")).unwrap(),
    );
    let store = make_store(&f);
    let data = call(&a, &store, &["new", "--title", "Review"], 0);
    let id = arg(&data, "id");
    let rev = arg(&data, "revision");
    call(&a, &store, &["publish", id, "--if-match", rev], 0);
    call(&b, &store, &["sync", "--pull"], 0);
    let [mut ca, mut cb] = [&a, &b].map(|root| {
        client(root, &store, &["claim", id, "--if-match", rev])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .unwrap()
    });
    let first = ca.wait().unwrap().success();
    assert_ne!(first, cb.wait().unwrap().success());
    let (winner, other) = if first { (&a, &b) } else { (&b, &a) };
    let pull = call(other, &store, &["sync", "--pull"], 0);
    assert_eq!(pull[0]["heldHere"], false);
    let claimed = arg(&pull[0], "revision");
    call(
        other,
        &store,
        &["promote", id, "--task", "stolen", "--if-match", claimed],
        1,
    );
    call(other, &store, &["release", id, "--if-match", claimed], 1);
    let open = call(winner, &store, &["release", id, "--if-match", claimed], 0);
    assert_ne!(open["revision"], rev);
    let closed = call(
        winner,
        &store,
        &[
            "dismiss",
            id,
            "--reason",
            "Duplicate",
            "--if-match",
            arg(&open, "revision"),
        ],
        0,
    );
    assert_eq!(closed["status"], "dismissed");
}

#[test]
fn route_directed_chain_cycles_ties_and_missing_peer() {
    let f = Fixture::new();
    let org = f.copy("organization");
    let a = org.join("app-workspace");
    let b = org.join("company-root");
    let c = org.join("design-workspace");
    query(&a, &["workspace", "link", "org", "../company-root"]);
    put(
        &c,
        "workspace-routing.json",
        r#"{"workspaceId":"orchard-design","description":"Typography","topics":["排版"],"owns":["orchard/layout"]}"#,
    );
    assert_eq!(
        query(&a, &["workspace", "list"])["result"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    let result = query(
        &a,
        &["workspace", "route", "检查排版", "--repo", "orchard/layout"],
    );
    let best = &result["result"]["candidates"][0];
    assert_eq!(result["result"]["recommended"], "orchard-design");
    assert_eq!(
        best["via"],
        json!(["orchard-app", "orchard", "orchard-design"])
    );
    assert_eq!(best["reasons"], json!(["owns", "topic"]));
    assert_eq!(result["result"]["candidates"].as_array().unwrap().len(), 4);
    let limited = query(&a, &["workspace", "route", "检查排版", "--max-depth", "1"]);
    assert_eq!(limited["result"]["candidates"].as_array().unwrap().len(), 2);
    assert!(limited["result"]["recommended"].is_null());
    put(
        &b,
        "workspace-routing.json",
        r#"{"workspaceId":"orchard","topics":["排版"]}"#,
    );
    assert!(query(&a, &["workspace", "route", "检查排版"])["result"]["recommended"].is_null());
    put(
        &b,
        "workspace-kit.local.json",
        r#"{"links":{"content":"../missing"}}"#,
    );
    let result = query(&a, &["workspace", "route", "--repo", "orchard/layout"]);
    assert_eq!(result["result"]["incomplete"], true);
    assert!(result["result"]["recommended"].is_null());
    put(&b, "workspace-routing.json", r#"{"workspaceId":"fake"}"#);
    assert!(
        query(&a, &["workspace", "route", "排版"])["result"]["incomplete"]
            .as_bool()
            .unwrap()
    );
    assert!(!a.join("local").exists());
}

#[test]
fn catalog_targets_without_checkout_and_offline_preview() {
    let f = Fixture::new();
    let root = f.copy("minimal");
    let store = make_store(&f);
    let repo = f.0.join("index");
    fs::create_dir(&repo).unwrap();
    git(&repo, &["init", "--quiet", "--template=", "-b", "wk-todos"]);
    put(
        &repo,
        "routes.json",
        r#"{"workspaces":[{"workspaceId":"parent"},{"workspaceId":"design","topics":["layout"]}],"links":{"starter":["parent"],"parent":["design"]}}"#,
    );
    git(&repo, &["add", "routes.json"]);
    git(
        &repo,
        &[
            "-c",
            "user.name=test",
            "-c",
            "user.email=test@example.org",
            "commit",
            "-m",
            "Add routes",
        ],
    );
    git(&repo, &["push", store.to_str().unwrap(), "wk-todos"]);
    call(&root, &store, &["sync", "--pull"], 0);
    let response = Command::new(candidate())
        .env_clear()
        .current_dir(&root)
        .env("WK_TODO_STORE", &store)
        .env("PATH", root.join("no-git"))
        .args(["workspace", "route", "layout", "--json"])
        .output()
        .unwrap();
    assert!(response.status.success());
    let routes: Value = serde_json::from_slice(&response.stdout).unwrap();
    assert_eq!(routes["result"]["recommended"], "design");
    assert!(routes["result"]["catalogSyncedAt"].is_number());
    assert!(routes["result"]["candidates"][0].get("root").is_none());
    let draft = call(
        &root,
        &store,
        &["new", "--target", "design", "--title", "Layout"],
        0,
    );
    let publish = [
        "publish",
        arg(&draft, "id"),
        "--if-match",
        arg(&draft, "revision"),
    ];
    // The directory changes after selection. Review the new route before retrying.
    put(
        &repo,
        "routes.json",
        r#"{"workspaces":[{"workspaceId":"design","topics":["layout"]}],"links":{"starter":["design"]}}"#,
    );
    git(
        &repo,
        &[
            "-c",
            "user.name=test",
            "-c",
            "user.email=test@example.org",
            "commit",
            "-am",
            "Update routes",
        ],
    );
    git(&repo, &["push", store.to_str().unwrap(), "wk-todos"]);
    let head = git(&store, &["rev-parse", "wk-todos"]);
    call(&root, &store, &publish, 1);
    assert_eq!(git(&store, &["rev-parse", "wk-todos"]), head);
    call(&root, &store, &["sync", "--pull"], 0);
    assert_eq!(
        call(&root, &store, &["show", arg(&draft, "id")], 0)["syncState"],
        "local"
    );
    call(&root, &store, &publish, 0);
    assert!(git(&store, &["show", "wk-todos:routes.json"]).contains("layout"));
}

#[test]
fn invalid_writes_and_bilingual_todo_help_are_offline() {
    let f = Fixture::new();
    let a = f.copy("minimal");
    for lang in ["en", "zh"] {
        let help = run(&a, &["todo", "--help", "--lang", lang], false, 0);
        for op in [
            "new", "claim", "publish", "list", "show", "release", "dismiss", "promote", "sync",
        ] {
            assert!(help.contains(&format!("wk todo {op}")));
        }
        let spec: Value =
            serde_json::from_str(&run(&a, &["todo", "--lang", lang], true, 0)).unwrap();
        assert_eq!(spec["result"]["id"], "todo");
        assert!(spec.get("workspace").is_none());
    }
    for args in [
        &[
            "todo", "new", "--target", "a", "--target", "b", "--title", "Example",
        ][..],
        &["todo", "new", "--title", "--target"],
        &["todo", "publish", "a"],
        &["todo", "sync", "--pull", "--push", "a"],
        &["todo", "sync", "--pull", "--result", "skip"],
        &["todo", "promote", "a", "--task", "b"],
        &["todo", "publish", "a", "--dry-run", "--dry-run=false"],
        &["workspace", "route", "--max-depth", "9"],
    ] {
        run(&a, args, true, 2);
    }
    run(
        &a,
        &["todo", "new", "--title", "x\n## Scope and authorization"],
        true,
        1,
    );
    run(
        &a,
        &["todo", "new", "--target", "../bad", "--title", "Example"],
        true,
        1,
    );
    assert!(!a.join("local").exists());
    put(&a, "workspace-kit.local.json", r#"{"exclude":["todo"]}"#);
    run(&a, &["todo", "new", "--title", "Example"], true, 1);
    assert!(!a.join("local").exists());
}

#[test]
fn check_detects_bad_routing_and_duplicate_sources_without_reading_private_cache() {
    let f = Fixture::new();
    let a = f.copy("minimal");
    put(&a, "local/todo/td-old.json", "malformed");
    query(&a, &["check"]);
    put(&a, "workspace-routing.json", r#"{"workspaceId":"another"}"#);
    for area in ["task/a", "archive/b"] {
        put(
            &a,
            &format!("{area}/TASK.md"),
            "# Check\n- Status: done\n- Kind: review\n- Source Todo: td-one\n",
        );
        put(&a, &format!("{area}/AGENTS.md"), "Review only.");
    }
    let data = Command::new(candidate())
        .env_clear()
        .current_dir(&a)
        .args(["check", "--json"])
        .output()
        .unwrap();
    assert_eq!(data.status.code(), Some(1));
    let result: Value = serde_json::from_slice(&data.stdout).unwrap();
    let issues = result["result"]["findings"].as_array().unwrap();
    assert!(issues.iter().any(|f| f["code"] == "workspace.routing"));
    assert!(issues.iter().any(|f| f["code"] == "task.reference"));
}

// Exercise failure boundaries that are hard to reproduce with a real network.
#[test]
fn lost_receipt_and_interrupted_promotion_recover_one_card() {
    use kit_core::{
        Error, Language, TaskId, Workspace,
        todo::{Action, Todo, TodoError, TodoStatus, TodoStore},
    };
    #[derive(Default)]
    struct Store {
        saved: Option<Todo>,
        fail_before: bool,
        fail_after: bool,
    }
    impl TodoStore for Store {
        fn identity(&self) -> &str {
            "test"
        }
        fn ids(&self, _: &str) -> Result<Vec<String>, Error> {
            Ok(self.saved.iter().map(|r| r.meta.id.clone()).collect())
        }
        fn get(&self, _: &str, _: &str) -> Result<Option<Todo>, Error> {
            Ok(self.saved.clone())
        }
        fn put(&mut self, todo: &Todo) -> Result<(), Error> {
            if self.fail_before {
                return Err(TodoError::Push.into());
            }
            self.saved = Some(todo.clone());
            if self.fail_after {
                return Err(TodoError::Push.into());
            }
            Ok(())
        }
    }
    let f = Fixture::new();
    let a = f.copy("minimal");
    let ws = Workspace::open(&a).unwrap();
    let mut store = Store::default();
    let draft = ws
        .new_todo(
            "starter",
            "Inspect report",
            "## Scope and authorization",
            vec![],
        )
        .unwrap();
    let id = &draft.todo.meta.id;
    let published = ws
        .change_todo(&mut store, id, &draft.revision, Action::Publish)
        .unwrap();
    store.fail_after = true;
    assert!(
        ws.change_todo(&mut store, id, &published.revision, Action::Claim("Alex"))
            .is_err()
    );
    assert_eq!(ws.todo(id).unwrap().sync_state, "pending");
    let claimed = ws.pull_todos(&store).unwrap().pop().unwrap();
    assert!(claimed.held_here);
    store.fail_after = false;
    store.fail_before = true;
    let task = TaskId::new("review").unwrap();
    let promote = || Action::Promote(&task, Language::English);
    assert!(
        ws.change_todo(&mut store, id, &claimed.revision, promote())
            .is_err()
    );
    let body = fs::read_to_string(a.join("task/review/TASK.md")).unwrap();
    assert_eq!(body.matches("\n## Scope and authorization").count(), 1);
    let card = ws.read(&task).unwrap();
    assert!(card.summary().unwrap().authorization.is_empty());
    assert_eq!(ws.pull_todos(&store).unwrap()[0].sync_state, "pending");
    store.fail_before = false;
    assert!(
        ws.change_todo(&mut store, id, &claimed.revision, Action::Release)
            .is_err()
    );
    let alternate = TaskId::new("alternative").unwrap();
    assert!(
        ws.change_todo(
            &mut store,
            id,
            &claimed.revision,
            Action::Promote(&alternate, Language::English)
        )
        .is_err()
    );
    let linked = ws
        .change_todo(&mut store, id, &claimed.revision, promote())
        .unwrap();
    assert_eq!(linked.todo.meta.status, TodoStatus::Linked);
    assert_eq!(ws.read(&task).unwrap().revision, card.revision);
    assert!(!a.join("task/alternative").exists());
    let done = body.replace("planned", "done");
    put(&a, "task/review/TASK.md", &done);
    ws.queue_completion("test", id, &linked.revision, Some("First review"), None)
        .unwrap();
    put(
        &a,
        "task/review/TASK.md",
        format!("{done}\nUpdated evidence\n"),
    );
    assert_eq!(ws.todo(id).unwrap().sync_state, "conflict");
    assert!(
        ws.change_todo(
            &mut store,
            id,
            &linked.revision,
            Action::Complete {
                result: None,
                evidence: None
            }
        )
        .is_err()
    );
    ws.queue_completion("test", id, &linked.revision, Some("Second review"), None)
        .unwrap();
    assert_eq!(ws.todo(id).unwrap().sync_state, "pending");
    put(
        &a,
        "task/review/TASK.md",
        body.replace(id, "other").replace("planned", "done"),
    );
    assert_eq!(ws.todo(id).unwrap().sync_state, "conflict");
    assert!(
        ws.queue_completion("test", id, &linked.revision, None, None)
            .is_err()
    );
    assert_eq!(store.saved.unwrap().meta.status, TodoStatus::Linked);
}

#[test]
fn shared_data_requires_consistent_identity_and_safe_paths() {
    use kit_core::todo::Todo;
    let text = "---\nid: td-test\nworkspaceId: starter\nstatus: open\n---\n# Title\n";
    assert!(Todo::parse(text, "starter", "td-test").is_ok());
    assert!(Todo::parse(text, "other", "td-test").is_err());
    assert!(Todo::parse(text, "starter", "other").is_err());
    assert!(Todo::parse(&text.replace("open", "linked"), "starter", "td-test").is_err());
    assert!(
        Todo::parse(
            &text.replace("open", "open\nprivatePath: secret"),
            "starter",
            "td-test"
        )
        .is_err()
    );
    assert!(
        Todo::parse(
            &text.replace("Title", &"e".repeat(65536)),
            "starter",
            "td-test"
        )
        .is_err()
    );
    let f = Fixture::new();
    let a = f.copy("minimal");
    let private = f.0.join("outside");
    fs::create_dir(&private).unwrap();
    fs::create_dir(a.join("local")).unwrap();
    symlink(&private, a.join("local/todo")).unwrap();
    run(&a, &["todo", "new", "--title", "Do not follow"], true, 1);
    assert_eq!(fs::read_dir(private).unwrap().count(), 0);
}
