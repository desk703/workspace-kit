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
fn roundtrip_without_the_original_task_or_proposer_cache() {
    let f = Fixture::new();
    let sender = f.copy("minimal");
    let target = f.copy("team");
    let store = make_store(&f);
    let draft = query(
        &sender,
        &[
            "todo",
            "new",
            "--title",
            "核对问卷",
            "--target",
            "team-zh",
            "--background",
            "第一条\n第二条",
            "--expect",
            "注明分母",
        ],
    )["result"]
        .clone();
    let id = arg(&draft, "id");
    assert_eq!(draft["published"], false);
    assert_eq!(draft["sourceWorkspaceId"], "starter");
    let preview = call(
        &sender,
        &store,
        &["publish", id, "--dry-run", "--lang", "zh"],
        0,
    );
    let path = arg(&preview, "path");
    assert_eq!(path, format!("team-zh/todo/{id}.md"));
    assert!(git(&store, &["for-each-ref"]).is_empty());
    let posted = call(&sender, &store, &["publish", id, "--lang", "zh"], 0);
    assert_eq!(posted["published"], true);
    assert_eq!(
        git(&store, &["show", &format!("wk-todos:{path}")]),
        preview["body"]
    );
    call(
        &sender,
        &store,
        &["promote", id, "--task", "wrong-place"],
        1,
    );
    assert!(!sender.join("task/wrong-place").exists());
    let inbox = call(&target, &store, &["sync"], 0);
    assert_eq!(inbox["changed"], json!([posted]));
    let active = call(
        &target,
        &store,
        &["promote", id, "--task", "review", "--lang", "zh"],
        0,
    );
    assert_eq!(active["status"], "in_progress");
    assert_eq!(active["taskId"], "review");
    let card = query(&target, &["task", "show", "review"]);
    assert_eq!(card["result"]["task"]["sourceTodo"], id);
    assert_eq!(card["result"]["task"]["status"], "planned");
    let body = arg(&card["result"], "body");
    assert!(
        body.contains("第一条") && body.contains("注明分母") && body.contains("## 范围与授权\n\n")
    );
    put(
        &target,
        "task/review/TASK.md",
        format!("{body}\nprivate note XYZ\n"),
    );
    call(
        &target,
        &store,
        &["update", id, "--progress", "已核对，待复查"],
        0,
    );
    query(&target, &["task", "update", "review", "--status", "done"]);
    query(&target, &["task", "archive", "review"]);
    let current = call(&sender, &store, &["sync"], 0);
    assert_eq!(current["changed"][0]["status"], "in_progress");
    assert_eq!(current["changed"][0]["progress"], "已核对，待复查");
    // Independent checkouts on another machine, without a Task or cache.
    let fresh = Fixture::new();
    let elsewhere = fresh.copy("team");
    assert!(!elsewhere.join("task/review").exists());
    call(&elsewhere, &store, &["sync"], 0);
    let done = call(
        &elsewhere,
        &store,
        &["update", id, "--status", "done", "--result", "PR #12"],
        0,
    );
    assert_eq!(done["status"], "done");
    let fresh_sender = fresh.copy("minimal");
    assert_eq!(
        call(&fresh_sender, &store, &["sync"], 0)["changed"],
        json!([done])
    );
    assert_eq!(
        call(&sender, &store, &["sync"], 0)["changed"],
        json!([done])
    );
    assert_eq!(
        call(&sender, &store, &["sync"], 0),
        json!({"changed":[],"removed":[]})
    );
    assert_eq!(query(&sender, &["todo", "list"])["result"], json!([]));
    assert_eq!(
        query(&sender, &["todo", "list", "--archived"])["result"],
        json!([done])
    );
    assert_eq!(
        query(&sender, &["todo", "list", "--status", "done"])["result"],
        json!([done])
    );
    assert_eq!(
        query(&sender, &["todo", "show", id])["result"]["result"],
        "PR #12"
    );
    let shared = git(&store, &["show", &format!("wk-todos:{path}")]);
    for secret in [
        "private note",
        "taskRef",
        "claimId",
        "version:",
        "task/review",
        "范围与授权",
    ] {
        assert!(!shared.contains(secret), "{secret}");
    }
    assert_eq!(
        git(&store, &["ls-tree", "-r", "--name-only", "wk-todos"]).trim(),
        path
    );
    call(&sender, &store, &["remove", id], 0);
    assert_eq!(call(&target, &store, &["sync"], 0)["removed"], json!([id]));
    run(&target, &["todo", "show", id], true, 1);
    assert!(
        fs::read_to_string(target.join("archive/review/TASK.md"))
            .unwrap()
            .contains("private note XYZ")
    );
    assert!(git(&store, &["ls-tree", "-r", "--name-only", "wk-todos"]).is_empty());
    assert!(git(&store, &["show", &format!("wk-todos^:{path}")]).contains("PR #12"));
}

#[test]
fn drafts_are_offline_and_archive_by_status_only() {
    let f = Fixture::new();
    let a = f.copy("minimal");
    let draft = query(&a, &["todo", "new", "--title", "Local"])["result"].clone();
    let id = arg(&draft, "id");
    assert_eq!(draft["workspaceId"], "starter");
    assert!(draft.get("sourceWorkspaceId").is_none());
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
    assert_eq!(query(&a, &["todo", "list"])["result"][0], draft);
    query(&a, &["todo", "promote", id, "--task", "local-card"]);
    assert_eq!(
        query(&a, &["todo", "show", id])["result"]["published"],
        false
    );
    query(&a, &["todo", "remove", id]);
    assert!(a.join("task/local-card/TASK.md").is_file());
    assert_eq!(query(&a, &["todo", "list"])["result"], json!([]));
}

#[test]
fn sync_preserves_drafts_other_targets_and_unrelated_git_files() {
    let f = Fixture::new();
    let store = make_store(&f);
    let a = f.copy("minimal");
    let b = f.copy("team");
    let c = f.copy("team-en");
    let local = query(&b, &["todo", "new", "--title", "Private"])["result"].clone();
    let first = call(
        &a,
        &store,
        &["new", "--title", "one", "--target", "team-zh"],
        0,
    );
    let second = call(&a, &store, &["new", "--title", "two"], 0);
    let id = arg(&first, "id");
    let other = arg(&second, "id");
    for key in [id, other] {
        call(&a, &store, &["publish", key], 0);
    }
    assert_eq!(
        call(&b, &store, &["sync"], 0)["changed"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    assert_eq!(call(&c, &store, &["sync"], 0)["changed"], json!([]));
    call(&a, &store, &["update", id, "--status", "dismissed"], 0);
    call(&b, &store, &["remove", id], 1);
    assert_eq!(
        call(&b, &store, &["sync"], 0)["changed"][0]["status"],
        "dismissed"
    );
    call(&b, &store, &["update", id, "--status", "open"], 0);
    call(&b, &store, &["remove", id], 0);
    assert_eq!(call(&a, &store, &["sync"], 0)["removed"], json!([id]));
    assert_eq!(query(&b, &["todo", "list"])["result"], json!([local]));
    assert_eq!(
        git(&store, &["ls-tree", "-r", "--name-only", "wk-todos"]).trim(),
        format!("starter/todo/{other}.md")
    );
    assert!(
        git(
            &store,
            &["show", &format!("wk-todos:starter/todo/{other}.md")]
        )
        .contains("# two")
    );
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
fn missing_store_or_failed_push_does_not_discard_cached_work() {
    let f = Fixture::new();
    let root = f.copy("minimal");
    let store = make_store(&f);
    let draft = call(&root, &store, &["new", "--title", "Review"], 0);
    let id = arg(&draft, "id");
    let published = call(&root, &store, &["publish", id], 0);
    let receipt = git(&store, &["rev-parse", "wk-todos"]);
    call(&root, &store, &["publish", id], 0);
    assert_eq!(receipt, git(&store, &["rev-parse", "wk-todos"]));
    let other = Fixture::new();
    let alternate = make_store(&other);
    call(&root, &alternate, &["remove", id], 1);
    call(&root, &alternate, &["sync"], 0);
    assert_eq!(query(&root, &["todo", "show", id])["result"], published);
    // A branch restriction on the private bare repo rejects updates.
    git(
        &store,
        &["config", "receive.hideRefs", "refs/heads/wk-todos"],
    );
    call(
        &root,
        &store,
        &["update", id, "--progress", "unconfirmed"],
        1,
    );
    call(&root, &store, &["remove", id], 1);
    assert_eq!(receipt, git(&store, &["rev-parse", "wk-todos"]));
    assert_eq!(query(&root, &["todo", "show", id])["result"], published);
    let failed = client(&root, &store, &["promote", id, "--task", "attempt"])
        .output()
        .unwrap();
    assert_eq!(failed.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&failed.stderr).contains("Local task created"));
    assert!(root.join("task/attempt/TASK.md").exists());
    git(&store, &["config", "--unset", "receive.hideRefs"]);
    call(&root, &store, &["update", id, "--status", "in_progress"], 0);
    fs::rename(&store, f.0.join("offline.git")).unwrap();
    call(&root, &store, &["sync"], 1);
    call(&root, &store, &["remove", id], 1);
    assert_eq!(
        query(&root, &["todo", "show", id])["result"]["status"],
        "in_progress"
    );
}

#[test]
fn only_the_new_interface_is_advertised_and_invalid_writes_stay_offline() {
    let f = Fixture::new();
    let a = f.copy("minimal");
    for lang in ["zh", "en"] {
        let help = run(&a, &["todo", "--lang", lang, "--help"], false, 0);
        for op in [
            "new", "list", "show", "publish", "sync", "promote", "update", "remove",
        ] {
            assert!(help.contains(&format!("wk todo {op}")));
        }
        for old in [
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
        kit_core::todo::Todo::parse(example, "studio", "td-review").unwrap();
    }
    for args in [
        &["todo", "new", "--title", "--target"][..],
        &[
            "todo", "new", "--target", "one", "--target", "two", "--title", "Example",
        ],
        &["todo", "publish"],
        &["todo", "promote", "a"],
        &["todo", "update", "a"],
        &["todo", "list", "--status", "linked"],
        &["todo", "list", "--archived", "--status", "open"],
        &["todo", "claim", "a"],
        &["todo", "release", "a"],
        &["todo", "sync", "--push", "a"],
        &["todo", "remove"],
        &["todo", "update", "a", "--result", "--status"],
        &["todo", "publish", "a", "--dry-run", "--dry-run=false"],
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
    assert!(!a.join("local").exists());
}

#[test]
fn malformed_and_excluded_data_cannot_escape_local_or_shared_paths() {
    use kit_core::todo::Todo;
    let text = "---\nid: td-test\nworkspaceId: starter\nstatus: open\n---\n# Title\n\n## Progress\n\nReading\n";
    assert!(Todo::parse(text, "starter", "td-test").is_ok());
    assert!(Todo::parse(text, "another", "td-test").is_err());
    assert!(Todo::parse(text, "starter", "other").is_err());
    for changed in [
        text.replace("open", "linked"),
        text.replace("open", "open\nlocalPath: private"),
        text.replace("Title", &"t".repeat(65536)),
        format!("{text}\n## 进展\nAgain\n"),
    ] {
        assert!(Todo::parse(&changed, "starter", "td-test").is_err());
    }
    let f = Fixture::new();
    let a = f.copy("minimal");
    put(&a, "workspace-kit.local.json", r#"{"exclude":["todo"]}"#);
    run(&a, &["todo", "new", "--title", "Example"], true, 1);
    assert!(!a.join("local").exists());
    put(&a, "workspace-kit.local.json", "{}");
    let private = f.0.join("outside");
    fs::create_dir(&private).unwrap();
    fs::create_dir(a.join("local")).unwrap();
    symlink(&private, a.join("local/todo")).unwrap();
    run(&a, &["todo", "new", "--title", "Do not follow"], true, 1);
    assert_eq!(fs::read_dir(private).unwrap().count(), 0);
    put(
        &a,
        "workspace-kit.json",
        r#"{"schemaVersion":2,"id":"starter","name":"Example","description":"bad\nrole"}"#,
    );
    run(&a, &["workspace", "list", "--tree"], true, 1);
}

#[test]
fn git_sharing_only_stages_the_selected_file_and_handles_an_unavailable_branch() {
    let f = Fixture::new();
    let a = f.copy("minimal");
    let store = make_store(&f);
    let seed = f.0.join("seed");
    fs::create_dir(&seed).unwrap();
    git(&seed, &["init", "-q", "--template=", "-b", "wk-todos"]);
    put(&seed, "README.md", "Keep this file\n");
    git(&seed, &["add", "README.md"]);
    git(
        &seed,
        &[
            "-c",
            "user.name=test",
            "-c",
            "user.email=test@example.org",
            "commit",
            "-qm",
            "Seed",
        ],
    );
    git(&seed, &["push", store.to_str().unwrap(), "wk-todos"]);
    git(&seed, &["push", store.to_str().unwrap(), "HEAD:main"]);
    let main = git(&store, &["rev-parse", "main"]);
    let draft = call(&a, &store, &["new", "--title", "Public"], 0);
    let id = arg(&draft, "id");
    call(&a, &store, &["publish", id], 0);
    git(
        &store,
        &["config", "uploadpack.hideRefs", "refs/heads/wk-todos"],
    );
    assert_eq!(call(&a, &store, &["sync"], 0)["removed"], json!([]));
    assert_eq!(
        query(&a, &["todo", "show", id])["result"]["published"],
        true
    );
    git(&store, &["config", "--unset", "uploadpack.hideRefs"]);
    call(
        &a,
        &store,
        &["update", id, "--status", "done", "--result", "Passed"],
        0,
    );
    call(&a, &store, &["remove", id], 0);
    assert_eq!(main, git(&store, &["rev-parse", "main"]));
    assert_eq!(
        git(&store, &["ls-tree", "-r", "--name-only", "wk-todos"]),
        "README.md\n"
    );
    assert_eq!(
        git(&store, &["show", "wk-todos:README.md"]),
        "Keep this file\n"
    );
}
