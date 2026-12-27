use super::*;

#[test]
fn external_checks_require_an_explicit_name_and_preserve_arguments_streams_and_status() {
    let f = Fixture::new();
    let w = f.copy("minimal");
    let probe = f.0.join("check-probe.exe");
    let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/check.rs");
    assert!(
        Command::new("rustc")
            .arg("--edition=2024")
            .arg(script)
            .arg("-o")
            .arg(&probe)
            .status()
            .unwrap()
            .success()
    );
    let literal = "$(touch unexpected); * 'two words'";
    put(&w, "workspace-kit.json", json!({
        "schemaVersion": 2, "id": "studio", "name": "Studio",
        "checks": {"ci": {"description":"Inspect only", "command":[probe, literal, "two words"]}}
    }).to_string());
    let here = w.join("context");
    let before = untouched(&f.0);
    for lang in ["--lang=en", "--lang=zh"] {
        let result = query(&here, &[lang, "check", "list"]);
        assert_eq!(result["result"], json!({"ci":"Inspect only"}));
        assert_eq!(
            run(&here, &[lang, "check", "list"], false, 0),
            "ci Inspect only\n"
        );
        for args in [
            &["check", "run", "ci", "--json"][..],
            &["--json", "check", "run", "ci", "--json=false"],
            &["check", "run", "ci", "--root", "--help"],
            &["check", "run", "ci", "--root=", "--root=.."],
            &["--root=..", "check", "run", "ci", "--root=."],
            &["check", "run", "ci", "extra"],
        ] {
            run(&here, &[&[lang], args].concat(), false, 2);
        }
        run(&here, &[lang, "check", "run", "ci", "--help"], false, 0);
        let err = run(&here, &[lang, "check", "run", "unknown"], false, 1);
        assert!(err.contains("unknown") && !err.contains(literal));
        let report = query(&w, &[lang, "check"]);
        assert_eq!(report["result"]["ok"], true);
        assert_eq!(untouched(&f.0), before);
    }
    let result = Command::new(candidate())
        .current_dir(&here)
        .env_clear()
        .args(["check", "run", "ci"])
        .output()
        .unwrap();
    assert_eq!(result.status.code(), Some(23));
    assert_eq!(
        String::from_utf8(result.stdout).unwrap(),
        format!("2\n{literal}\ntwo words\n")
    );
    assert_eq!(result.stderr, b"diagnostic\n");
    assert_eq!(fs::read(w.join("calls")).unwrap(), b"called\n");
    assert!(!w.join("unexpected").exists());

    put(
        &w,
        "workspace-kit.json",
        json!({
            "schemaVersion":2,"id":"test","name":"test",
            "checks":{
                "failure":{"description":"negative","command":[probe,"fixture-failure"]},
                "sample":{"description":"test","command":[probe,"hello ; $world"]}
            }
        })
        .to_string(),
    );
    let root = w.to_str().unwrap();
    let explicit =
        |args: &[&str], json, code| run(&f.0, &[args, &["--root", root]].concat(), json, code);
    let listed: Value = serde_json::from_str(&explicit(&["check", "list"], true, 0)).unwrap();
    assert_eq!(
        listed["result"],
        json!({"failure":"negative","sample":"test"})
    );
    explicit(&["check", "run", "unknown"], false, 1);
    assert_eq!(
        explicit(&["check", "run", "failure"], false, 23),
        "fixture diagnostic\n"
    );
    for args in [&[][..], &["check"], &["check", "list"]] {
        let result = explicit(args, false, 0);
        if args.len() == 2 {
            assert_eq!(result, "failure negative\nsample test\n");
        }
        assert!(!w.join("called").exists());
    }
    explicit(&["check", "run", "sample"], false, 0);
    assert_eq!(fs::read(w.join("called")).unwrap(), b"yes");
}

#[test]
fn registration_edits_only_the_shared_marker_and_honors_task_context() {
    let f = Fixture::new();
    let a = f.copy("minimal");
    let b = f.copy("team-en");
    let peer = untouched(&b);
    let links = query(&a, &["workspace", "link", "team", "../team-en"]);
    assert_eq!(links["result"][0]["id"], "team-en");
    assert_eq!(links["result"][0]["declared"], "../team-en");
    assert_eq!(links["result"][0]["path"], json!(b));
    assert_eq!(
        query(&a, &["repo", "add", "app", "toy/app"])["result"],
        json!({"app":"toy/app"})
    );
    assert!(!a.join("repos").exists());
    assert_eq!(
        query(&a, &["repo", "path", "app"])["result"],
        json!(a.join("repos/app"))
    );
    run(
        &a,
        &["task", "new", "bug", "--repos=app", "--task-copies=app"],
        false,
        0,
    );
    let bug = a.join("task/bug");
    fs::create_dir_all(bug.join("repos/app/.git")).unwrap();
    let before = untouched(&f.0);
    for (cwd, args) in [
        (&a, &["repo", "path", "app", "--task=bug"][..]),
        (&bug, &["repo", "path", "app"]),
        (&bug, &["--root=../..", "repo", "path", "app"]),
    ] {
        assert_eq!(query(cwd, args)["result"], json!(bug.join("repos/app")));
    }
    assert_eq!(
        query(&bug, &["repo", "list"])["result"][0]["state"],
        "unverified"
    );
    assert_eq!(
        query(&bug, &["repo", "status"])["result"][0]["state"],
        "unavailable"
    );
    for lang in ["--lang=en", "--lang=zh"] {
        for args in [
            &["workspace", "link", "team", "../team-en"][..],
            &["workspace", "link", "self", "."],
            &["repo", "remove", "app"],
            &["repo", "add", "app", "toy/other"],
            &["repo", "add", "none", "../secret"],
        ] {
            run(&a, &[&[lang], args].concat(), true, 1);
        }
        for args in [
            &["repo", "add", "extra"][..],
            &["workspace", "link", "team"],
            &["repo", "list", "--task="],
            &["repo", "path", "app", "--task=bug", "--task=other"],
            &["--root=.", "repo", "remove", "app", "--root=../team-en"],
            &["workspace", "unlink", "team", "--dry-run"],
        ] {
            run(&a, &[&[lang], args].concat(), true, 2);
        }
    }
    assert_eq!(untouched(&f.0), before);
    assert_eq!(
        query(&a, &["workspace", "unlink", "team"])["result"],
        json!([])
    );
    assert_eq!(untouched(&b), peer);
}

#[test]
fn explicit_git_checks_use_local_repositories_and_never_change_the_index() {
    let f = Fixture::new();
    let a = f.0.join("studio");
    fs::create_dir(&a).unwrap();
    run(&a, &["workspace", "init"], false, 0);
    run(&a, &["repo", "add", "app", "toy/app"], false, 0);
    let repo = a.join("repos/app");
    fs::create_dir_all(&repo).unwrap();
    let git = |dir: &Path, args: &[&str]| {
        let out = Command::new("git")
            .current_dir(dir)
            .env_clear()
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env(
                "GIT_CONFIG_GLOBAL",
                if cfg!(windows) { "NUL" } else { "/dev/null" },
            )
            .args(args)
            .output()
            .unwrap();
        assert!(out.status.success(), "{args:?} {out:?}");
    };
    for dir in [&a, &repo] {
        git(dir, &["init", "-q", "-b", "main"]);
    }
    git(
        &repo,
        &["remote", "add", "origin", "git@example.invalid:toy/app.git"],
    );
    put(&repo, "README", "first");
    git(&repo, &["add", "README"]);
    git(
        &repo,
        &[
            "-c",
            "user.name=Test",
            "-c",
            "user.email=t@example.invalid",
            "commit",
            "-qm",
            "fixture",
        ],
    );
    let explicit = |args: &[&str], code: i32| {
        let before = untouched(&f.0);
        let out = Command::new(candidate())
            .current_dir(&a)
            .env_clear()
            .env("GIT_DIR", a.join(".git"))
            .env("GIT_WORK_TREE", &a)
            .arg("--json")
            .args(args)
            .output()
            .unwrap();
        assert_eq!(out.status.code(), Some(code), "{out:?}");
        assert!(out.stderr.is_empty(), "{out:?}");
        assert_eq!(before, untouched(&f.0));
        serde_json::from_slice::<Value>(&out.stdout).unwrap()["result"].clone()
    };
    let row = &explicit(&["repo", "status", "app"], 0)[0];
    assert_eq!(row["branch"], "main");
    assert_eq!(row["commit"].as_str().unwrap().len(), 40);
    assert_eq!(row["state"], "clean");
    assert_eq!(explicit(&["check", "--git"], 0)["ok"], true);
    put(&repo, "README", "second");
    assert_eq!(explicit(&["repo", "status"], 0)[0]["state"], "modified");
    git(
        &repo,
        &[
            "remote",
            "set-url",
            "origin",
            "https://example.invalid/other/app.git",
        ],
    );
    assert_eq!(explicit(&["repo", "status"], 0)[0]["state"], "unavailable");
    assert_eq!(explicit(&["check", "--git"], 1)["ok"], false);
    assert_eq!(query(&a, &["check"])["result"]["ok"], true);
}

#[test]
fn upgrade_query_obeys_release_and_workspace_boundaries() {
    let f = Fixture::new();
    let root = &f.0;
    put(root, "workspace-kit.json", "malformed");
    let before = untouched(root);
    for lang in ["--lang=en", "--lang=zh"] {
        let help = run(root, &[lang, "update", "--help"], false, 0);
        assert!(
            help.contains("--check")
                && help.contains("--major")
                && help.contains(if lang == "--lang=en" {
                    "GitHub without installing"
                } else {
                    "查询 GitHub"
                })
        );
        for args in [
            &["--check=false"][..],
            &["--json"],
            &["--check", "--major"],
            &["--root", "."],
            &["latest"],
            &["--check", "-check=0"],
            &["-check=1", "--check=false"],
            &["--json", "--json=false"],
            &["--check", "--root", "."],
            &["--check", "--major=1"],
        ] {
            run(root, &[&[lang, "update"], args].concat(), false, 2);
        }
        run(root, &[lang, "--root=.", "update"], false, 2);
        if run(root, &["version"], false, 0).trim() == "dev" {
            let raw = run(root, &[lang, "update", "--check"], true, 0);
            let data: Value = serde_json::from_str(&raw).unwrap();
            assert_eq!(
                data,
                json!({"schemaVersion":2,"version":expected_version(),"result":{"current":"dev","available":false,"major":false,"updated":false}})
            );
            let msg = run(root, &[lang, "update", "--check"], false, 0);
            let err = run(root, &[lang, "update"], false, 1);
            let hint = if lang == "--lang=en" {
                "official release"
            } else {
                "正式发行版"
            };
            assert!(msg.contains(hint) && err.contains(hint));
        }
        assert_eq!(untouched(root), before);
    }
}

#[test]
fn agent_upgrade_hint_requires_consent_and_survives_ordinary_operations() {
    for (lang, hint) in [
        ("zh", "仅在用户明确要求时升级"),
        ("en", "only on explicit user request"),
    ] {
        let f = Fixture::new();
        let w = &f.0;
        run(w, &["workspace", "init", "--lang", lang], false, 0);
        let path = w.join("AGENTS.md");
        let guide = fs::read_to_string(&path).unwrap();
        assert!(guide.contains("wk update --check --json") && guide.contains(hint));
        run(w, &["task", "new", "sample"], false, 0);
        run(w, &["check"], false, 0);
        assert_eq!(fs::read_to_string(path).unwrap(), guide);
    }
}
