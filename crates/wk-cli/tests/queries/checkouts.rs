//! Real local Git fixtures. Never use the caller's checkout or a remote.
use super::*;

#[path = "handoff.rs"]
mod handoff;

fn local(exe: impl AsRef<std::ffi::OsStr>, cwd: &Path) -> Command {
    let mut c = Command::new(exe);
    c.current_dir(cwd)
        .env_clear()
        .env("PATH", std::env::var_os("PATH").unwrap())
        .env("HOME", cwd.join("empty-home"))
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env(
            "GIT_CONFIG_GLOBAL",
            if cfg!(windows) { "NUL" } else { "/dev/null" },
        )
        .env("GIT_ALLOW_PROTOCOL", "file");
    c
}

fn git(cwd: &Path, args: &[&str]) -> String {
    let out = local("git", cwd)
        .args([
            "-c",
            "user.name=Fixture",
            "-c",
            "user.email=test@example.invalid",
            "-c",
            "commit.gpgsign=false",
        ])
        .args(args)
        .output()
        .unwrap();
    assert!(out.status.success(), "{args:?} {out:?}");
    String::from_utf8(out.stdout).unwrap()
}

fn inspect(cwd: &Path, args: &[&str], code: i32) -> Value {
    let out = local(candidate(), cwd)
        .args(["--json", "--lang=en"])
        .args(args)
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(code), "{args:?} {out:?}");
    assert!(out.stderr.is_empty(), "{out:?}");
    let v: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(v["schemaVersion"], 2);
    assert_eq!(v["version"], expected_version());
    v["result"].clone()
}
fn path(p: &Path) -> &str {
    p.to_str().unwrap()
}
fn repository(dir: &Path, id: &str) {
    put(dir, "tracked", "original\n");
    git(dir, &["init", "-q", "-b", "main"]);
    git(
        dir,
        &[
            "remote",
            "add",
            "origin",
            &format!("https://example.invalid/{id}.git"),
        ],
    );
    git(dir, &["add", "tracked"]);
    git(dir, &["commit", "-qm", "base"]);
}
fn studio(f: &Fixture) -> (PathBuf, PathBuf) {
    let w = f.0.join("studio");
    let main = w.join("repos/app");
    repository(&main, "studio/app");
    query(&w, &["workspace", "init"]);
    query(&w, &["repo", "add", "app", "studio/app"]);
    query(&w, &["task", "new", "demo", "--kind", "dev"]);
    (w, main)
}

#[test]
fn bare_and_separate_admin_directories_protect_external_edits() {
    for (action, name, separate) in [
        ("archive", "local/base.git", false),
        ("restore", "local/data", false),
        ("archive", "docs/.hidden/storage", false),
        ("restore", "local/metadata", true),
    ] {
        let f = Fixture::new();
        let (w, main) = studio(&f);
        let (src, dst) = if action == "restore" {
            query(&w, &["task", "archive", "demo"]);
            ("archive/demo", "task/demo")
        } else {
            ("task/demo", "archive/demo")
        };
        let store = w.join(src).join(name);
        fs::create_dir_all(store.parent().unwrap()).unwrap();
        let external = f.0.join("external");
        if separate {
            git(
                &main,
                &[
                    "clone",
                    "-q",
                    "--separate-git-dir",
                    path(&store),
                    path(&main),
                    path(&external),
                ],
            );
        } else {
            git(&main, &["clone", "-q", "--bare", path(&main), path(&store)]);
            git(
                &store,
                &["worktree", "add", "-qb", "topic", path(&external)],
            );
        }
        put(&external, "tracked", "local edits\n");
        let worktrees = || git(&external, &["worktree", "list", "--porcelain"]);
        let status = || git(&external, &["status", "--porcelain"]);
        let registration = worktrees();
        let edits = status();
        assert!(edits.contains("M tracked"));
        let before = snapshot(&f.0);
        for lang in ["en", "zh"] {
            let err = run(&w, &["task", action, "demo", "--lang", lang], false, 1);
            assert!(err.contains("Git"), "{err}");
            assert!(!w.join(dst).exists());
            assert!(before == snapshot(&f.0));
        }
        assert_eq!(contents(&external, "tracked"), "local edits\n");
        assert_eq!(edits, status());
        assert_eq!(registration, worktrees());
    }
}

#[test]
fn required_checkout_from_docs_never_falls_back_or_moves_a_worktree() {
    let f = Fixture::new();
    let (w, main) = studio(&f);
    let here = w.join("task/demo/docs");
    fs::create_dir(&here).unwrap();
    let copy = w.join("task/demo/repos/app");
    query(&w, &["task", "new", "child", "--parent", "demo"]);
    query(
        &w,
        &[
            "task",
            "update",
            "demo",
            "--repos",
            "app",
            "--task-copies",
            "app",
            "--status",
            "active",
        ],
    );
    assert!(git(&main, &["status", "--porcelain"]).is_empty());
    let status = |want: &str, branch: &str| {
        let rows = inspect(&here, &["repo", "status", "app"], 0);
        assert_eq!(rows.as_array().unwrap().len(), 1);
        let row = &rows[0];
        assert_eq!(row["state"], want);
        assert_eq!(row["branch"].as_str().unwrap_or(""), branch);
        if want == "modified" {
            assert_eq!(row["taskCopy"], true);
            assert_eq!(row["path"], json!(copy));
        }
    };
    status("unavailable", "");
    let view = query(&here, &[]);
    let repos = view["result"]["repositories"].as_array().unwrap();
    assert_eq!(repos.len(), 1);
    assert!(repos[0]["warning"].as_str().unwrap().contains("missing"));
    denied(&here, &["repo", "path", "app"]);
    inspect(&here, &["check", "--git"], 1);
    fs::create_dir_all(copy.parent().unwrap()).unwrap();
    git(&main, &["worktree", "add", "-qb", "feature", path(&copy)]);
    put(&copy, "tracked", "draft\n");
    status("modified", "feature");
    query(&here, &["task", "update", "--task-copies", ""]);
    status("unavailable", "");
    denied(&here, &["repo", "path", "app"]);
    denied(&w, &["task", "archive", "demo"]);
    assert_eq!(contents(&copy, "tracked"), "draft\n");
    let moved = f.0.join("finished");
    git(&main, &["worktree", "move", path(&copy), path(&moved)]);
    let before = git(&main, &["worktree", "list", "--porcelain"]);
    let card = contents(&w, "task/demo/TASK.md");
    for action in ["archive", "restore"] {
        let t = &query(&w, &["task", action, "demo"])["result"];
        assert_eq!(t["status"], "active");
        assert_eq!(contents(&w, t["path"].as_str().unwrap()), card);
        assert_eq!(
            query(&w, &["task", "show", "child"])["result"]["task"]["parentId"],
            "demo"
        );
        assert_eq!(git(&main, &["worktree", "list", "--porcelain"]), before);
        assert!(git(&moved, &["status", "--porcelain"]).contains("M tracked"));
        assert_eq!(contents(&moved, "tracked"), "draft\n");
        inspect(&w, &["check", "--git"], 0);
    }
}

#[test]
fn two_same_origin_worktrees_keep_independent_heads_and_drafts() {
    let f = Fixture::new();
    let app = f.copy("organization").join("app-workspace");
    let repo = app.join("repos/client");
    repository(&repo, "orchard/client");
    let tasks = ["resize", "contrast"].map(|id| {
        let task = app.join("task").join(id);
        let tree = task.join("repos/client");
        git(&repo, &["worktree", "add", "-qb", id, path(&tree), "HEAD"]);
        git(&tree, &["commit", "--allow-empty", "-qm", id]);
        let head = git(&tree, &["rev-parse", "HEAD"]);
        put(&tree, "tracked", id);
        (id, task, tree, head)
    });
    inspect(&app, &["check", "--git"], 0);
    for (id, task, tree, head) in tasks {
        assert_eq!(
            query(&task, &["repo", "path", "client"])["result"],
            json!(tree)
        );
        let rows = inspect(&task, &["repo", "status"], 0);
        assert_eq!(rows.as_array().unwrap().len(), 1);
        let row = &rows[0];
        assert_eq!(row["taskCopy"], true);
        assert_eq!(row["commit"], head.trim());
        assert_eq!(row["branch"], id);
        assert_eq!(row["state"], "modified");
        assert_eq!(contents(&tree, "tracked"), id);
    }
    git(
        &repo,
        &[
            "worktree",
            "move",
            path(&app.join("task/resize/repos/client")),
            path(&app.join("parked")),
        ],
    );
    denied(&app, &["repo", "path", "client", "--task", "resize"]);
    let other = query(&app, &["repo", "path", "client", "--task", "contrast"]);
    assert_eq!(
        contents(Path::new(other["result"].as_str().unwrap()), "tracked"),
        "contrast"
    );
    assert_eq!(contents(&app, "parked/tracked"), "resize");
    assert!(git(&repo, &["status", "--porcelain"]).is_empty());
}

#[test]
fn mapped_checkout_identity_and_required_local_copies_are_independent() {
    let f = Fixture::new();
    let app = f.copy("organization").join("app-workspace");
    let repo = f.0.join("mirror");
    repository(&repo, "other/client");
    put(
        &app,
        "workspace-kit.local.json",
        r#"{"repositories":{"client":"../../mirror"}}"#,
    );
    let rows = inspect(&app, &["repo", "status"], 0);
    assert_eq!(rows.as_array().unwrap().len(), 1);
    assert_eq!(rows[0]["state"], "unavailable");
    assert_eq!(rows[0]["mapped"], true);
    git(
        &repo,
        &[
            "remote",
            "set-url",
            "origin",
            "https://example.invalid/orchard/client.git",
        ],
    );
    assert_eq!(
        query(&app, &["repo", "path", "client"])["result"],
        json!(repo)
    );
    assert_eq!(inspect(&app, &["repo", "status"], 0)[0]["state"], "clean");
    for id in ["resize", "contrast"] {
        let rows = inspect(&app, &["repo", "status", "--task", id], 0);
        assert_eq!(rows.as_array().unwrap().len(), 1);
        assert_eq!(rows[0]["taskCopy"], true);
        assert_eq!(rows[0]["path"], "");
        assert_eq!(rows[0]["state"], "unavailable");
        denied(&app, &["repo", "path", "client", "--task", id]);
        denied(&app, &["task", "archive", id]);
    }
    inspect(&app, &["check", "--git"], 1);
    let w = f.copy("minimal");
    query(&w, &["repo", "add", "sdk", "fixture/sdk"]);
    git(
        &repo,
        &[
            "remote",
            "set-url",
            "origin",
            "https://example.invalid/fixture/sdk.git",
        ],
    );
    put(&repo, "notes", "keep");
    put(
        &w,
        "workspace-kit.local.json",
        r#"{"repositories":{"sdk":"../mirror"}}"#,
    );
    inspect(&w, &["check", "--git"], 0);
    denied(&w, &["repo", "remove", "sdk"]);
    put(&w, "workspace-kit.local.json", "{}");
    let before = snapshot(&repo);
    query(&w, &["repo", "remove", "sdk"]);
    assert_eq!(query(&w, &["repo", "list"])["result"], json!([]));
    assert!(before == snapshot(&repo));
}

#[test]
fn fresh_clone_omits_only_machine_specific_data() {
    let f = Fixture::new();
    let w = f.0.join("work");
    let dest = f.0.join("clone");
    fs::create_dir(&w).unwrap();
    query(&w, &["workspace", "init", "--id", "studio"]);
    assert!(!w.join("README.md").exists());
    assert!(contents(&w, "AGENTS.md").contains("wk find"));
    git(&w, &["init", "-q"]);
    query(&w, &["task", "new", "shared", "--kind", "dev"]);
    git(&w, &["add", "."]);
    git(&w, &["commit", "-qm", "fixture"]);
    for name in [
        "workspace-kit.local.json",
        "local/db",
        "repos/a/HEAD",
        "task/shared/local/draft",
        "task/shared/repos/r/a",
        "archive/past/local/file",
        "archive/past/repos/a/file",
    ] {
        put(&w, name, "{}");
    }
    assert_eq!(
        git(&w, &["status", "--porcelain", "--untracked-files=all"]),
        ""
    );
    git(&w, &["clone", "-q", path(&w), path(&dest)]);
    report(&dest, 0);
    query(&dest, &["task", "show", "shared"]);
    for name in [
        "local",
        "workspace-kit.local.json",
        "repos",
        "task/shared/local",
        "task/shared/repos",
    ] {
        assert!(!dest.join(name).exists(), "{name}");
    }
    put(&dest, "local/db", "different");
    assert_eq!(contents(&w, "local/db"), "{}");
}

#[test]
fn explicit_git_validation_checks_ignores_and_redacts_tracked_local_entries() {
    let f = Fixture::new();
    git(&f.0, &["init", "-q"]);
    let w = f.0.join("nested");
    fs::create_dir(&w).unwrap();
    query(&w, &["workspace", "init"]);
    for id in ["one", "past"] {
        query(&w, &["task", "new", id]);
    }
    query(&w, &["task", "archive", "past"]);
    let rules = contents(&w, ".gitignore");
    let issues = |exit| {
        let result = inspect(&w, &["check", "--git"], exit);
        assert_eq!(result["ok"], exit == 0);
        result["findings"].clone()
    };
    put(&w, ".gitignore", format!("{rules}!/task/one/local/\n"));
    let one = issues(0);
    assert_eq!(one.as_array().unwrap().len(), 1);
    assert_eq!(one[0]["path"], "task/one/local/");
    assert_eq!(one[0]["code"], "local.ignore");
    put(&w, ".gitignore", "");
    assert_eq!(issues(0).as_array().unwrap().len(), 7);
    for name in [
        "workspace-kit.local.json",
        "local/private-db",
        "repos/private-repo/data",
        "task/one/local/private-draft",
        "archive/past/repos/private-repo/data",
    ] {
        put(&w, name, "{}");
        git(&w, &["add", "-f", name]);
    }
    put(&w, ".gitignore", rules);
    assert_eq!(report(&w, 0), json!([]));
    let before = git(&w, &["ls-files", "--stage"]);
    let items = issues(1);
    assert!(!items.to_string().contains("private-"));
    assert_eq!(items.as_array().unwrap().len(), 5);
    for item in items.as_array().unwrap() {
        assert_eq!(item["level"], "error");
        assert_eq!(item["code"], "local.tracked");
        assert!(!item["suggestion"].as_str().unwrap().is_empty());
    }
    assert_eq!(git(&w, &["ls-files", "--stage"]), before);
    git(
        &w,
        &[
            "rm",
            "--cached",
            "-r",
            "--",
            "local",
            "repos",
            "archive/past/repos",
            "task/one/local",
            "workspace-kit.local.json",
        ],
    );
    assert_eq!(issues(0), json!([]));
    assert_eq!(contents(&w, "local/private-db"), "{}");
}

#[test]
fn local_boundaries_distinguish_file_protection_and_absent_git() {
    for mode in ["file", "outside", "excluded"] {
        let f = Fixture::new();
        let w = &f.0;
        query(w, &["workspace", "init"]);
        if mode == "file" {
            put(w, "local", "private");
            one_issue(w, "error", "structure.invalid", "local");
            put(w, "workspace-kit.local.json", r#"{"exclude":["local"]}"#);
            assert_eq!(report(w, 0), json!([]));
            assert_eq!(contents(w, "local"), "private");
        } else {
            if mode == "excluded" {
                git(w, &["init", "-q"]);
                put(w, "workspace-kit.local.json", r#"{"exclude":[".git"]}"#);
            }
            assert_eq!(report(w, 0), json!([]));
            let items = &inspect(w, &["check", "--git"], 0)["findings"];
            assert_eq!(items.as_array().unwrap().len(), 1);
            assert_eq!(items[0]["level"], "warning");
            assert_eq!(items[0]["code"], "local.skipped");
            assert_eq!(items[0]["path"], ".git");
            for key in ["message", "suggestion"] {
                assert!(!items[0][key].as_str().unwrap().is_empty());
            }
        }
    }
}
