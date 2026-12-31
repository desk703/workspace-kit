//! Portable versions against real, isolated Git repositories. No network.
use super::*;

const RECORD: &str = "task/draft/versions.json";
const SAVE: &[&str] = &["task", "snapshot", "draft"];
const STATUS: &[&str] = &["repo", "status", "--task", "draft"];
const SHOW: &[&str] = &["task", "show", "draft", "--handoff"];

fn setup(f: &Fixture) -> PathBuf {
    let w = f.copy("minimal");
    for name in ["app", "sdk"] {
        let id = format!("studio/{name}");
        repository(&w.join("repos").join(name), &id);
        query(&w, &["repo", "add", name, &id]);
    }
    query(&w, &["task", "new", "draft", "--repos", "sdk,app"]);
    w
}

fn rejected(w: &Path, args: &[&str]) -> String {
    let before = snapshot(w);
    let out = local(candidate(), w).args(args).output().unwrap();
    assert_eq!(out.status.code(), Some(1), "{args:?} {out:?}");
    assert!(out.stdout.is_empty());
    assert!(before == snapshot(w), "unexpected write for {args:?}");
    String::from_utf8(out.stderr).unwrap()
}

#[test]
fn snapshot_limits_and_cli_guards_leave_the_original_record_untouched() {
    let f = Fixture::new();
    let w = setup(&f);
    let saved = inspect(&w, SAVE, 0);
    let original = snapshot(&w);
    for invalid in [
        &["--dry-run", "--dry-run=false"][..],
        &["--if-match=one", "--if-match=two"],
        &["--root=.", "--root=../other"],
        &["--archived"],
        &["--owner=unrelated"],
    ] {
        run(&w, &[SAVE, invalid].concat(), false, 2);
    }
    let display = local(candidate(), &w)
        .args(SAVE)
        .args(["--dry-run", "--lang=zh"])
        .output()
        .unwrap();
    assert!(display.status.success());
    let preview = String::from_utf8(display.stdout).unwrap();
    assert!(preview.contains("预览") && preview.contains(saved["revision"].as_str().unwrap()));
    let display = local(candidate(), &w)
        .args(STATUS)
        .arg("--lang=zh")
        .output()
        .unwrap();
    assert!(display.status.success());
    assert!(String::from_utf8(display.stdout).unwrap().contains("一致"));
    assert!(original == snapshot(&w));
    let mut versions = saved["versions"].clone();
    for key in ["base", "commit"] {
        versions["repositories"]["app"][key] = json!("a".repeat(64));
    }
    put(&w, RECORD, versions.to_string());
    assert_eq!(query(&w, SHOW)["result"]["versions"], versions);
    assert_eq!(inspect(&w, STATUS, 0)[0]["comparison"], "different");
}

#[test]
fn two_repositories_round_trip_through_a_fresh_clone_archive_and_restore() {
    let f = Fixture::new();
    let w = setup(&f);
    let app = w.join("repos/app");
    let card = contents(&w, "task/draft/TASK.md");
    assert!(query(&w, SHOW)["result"].get("versions").is_none());
    assert!(inspect(&w, STATUS, 0)[0].get("comparison").is_none());
    let before = snapshot(&w);
    let preview = inspect(&w.join("task/draft"), &["task", "snapshot", "--dry-run"], 0);
    assert!(before == snapshot(&w));
    assert_eq!(preview["dryRun"], true);
    assert_eq!(preview["path"], RECORD);
    let revision = preview["revision"].as_str().unwrap();
    let first = inspect(
        &w,
        &["task", "snapshot", "draft", "--if-match", revision],
        0,
    );
    assert_eq!(first["dryRun"], false);
    assert_eq!(first["versions"], preview["versions"]);
    let base = git(&app, &["rev-parse", "HEAD"]);
    git(&app, &["switch", "-qc", "feature/topic"]);
    put(&app, "tracked", "changed");
    git(&app, &["commit", "-qam", "progress"]);
    let commit = git(&app, &["rev-parse", "HEAD"]);
    let saved = inspect(&w, SAVE, 0);
    let versions = &saved["versions"];
    assert_eq!(
        versions["repositories"]["app"],
        json!({
            "id":"studio/app", "branch":"feature/topic", "base":base.trim(), "commit":commit.trim()
        })
    );
    assert_eq!(
        versions["repositories"]["sdk"],
        first["versions"]["repositories"]["sdk"]
    );
    let bytes = contents(&w, RECORD);
    assert_eq!(serde_json::from_str::<Value>(&bytes).unwrap(), *versions);
    assert!(!bytes.contains(path(&w)) && !bytes.contains("https://"));
    assert_eq!(card, contents(&w, "task/draft/TASK.md"));
    assert_eq!(query(&w, SHOW)["result"]["versions"], *versions);
    for lang in ["zh", "en"] {
        let text = run(
            &w,
            &["task", "show", "draft", "--handoff", "--lang", lang],
            false,
            0,
        );
        assert!(text.contains(commit.trim()) && text.contains(base.trim()));
    }
    put(&w, "task/draft/local/private.md", "not shared");
    put(&w, "task/draft/docs/notes.md", "shared");
    put(&w, "task/draft/output/image.png", [0, 255]);
    put(&w, "workspace-kit.local.json", "{}");
    git(&w, &["init", "-q", "-b", "main"]);
    git(&w, &["add", "."]);
    git(&w, &["commit", "-qm", "handoff"]);
    let dest = f.0.join("second");
    git(&w, &["clone", "-q", path(&w), path(&dest)]);
    for name in [
        "repos",
        "workspace-kit.local.json",
        "task/draft/local",
        "task/draft/output/image.png",
    ] {
        assert!(!dest.join(name).exists(), "{name}");
    }
    assert_eq!(contents(&dest, "task/draft/docs/notes.md"), "shared");
    assert_eq!(report(&dest, 0), json!([]));
    assert_eq!(query(&dest, SHOW)["result"]["versions"], *versions);
    let missing = inspect(&dest, STATUS, 0);
    assert_eq!(missing[0]["comparison"], "missing");
    assert_eq!(missing[0]["state"], "unavailable");
    assert_eq!(missing[0]["expected"], versions["repositories"]["app"]);
    rejected(&dest, SAVE);
    let second = dest.join("repos/app");
    git(&dest, &["clone", "-q", path(&app), path(&second)]);
    git(
        &second,
        &[
            "remote",
            "set-url",
            "origin",
            "https://example.invalid/studio/app.git",
        ],
    );
    assert_eq!(inspect(&dest, STATUS, 0)[0]["comparison"], "matched");
    git(&second, &["checkout", "-q", "--detach", base.trim()]);
    let diff = inspect(&dest.join("task/draft"), &["repo", "status", "app"], 0);
    assert_eq!(diff[0]["comparison"], "different");
    assert_eq!(diff[0]["commit"], base.trim());
    put(&second, "pending", "local edit");
    assert_eq!(inspect(&dest, STATUS, 0)[0]["comparison"], "modified");
    git(
        &second,
        &[
            "remote",
            "set-url",
            "origin",
            "https://example.invalid/wrong/app.git",
        ],
    );
    assert_eq!(inspect(&dest, STATUS, 0)[0]["comparison"], "unavailable");
    query(&w, &["task", "archive", "draft"]);
    git(&w, &["add", "-A"]);
    git(&w, &["commit", "-qm", "archive"]);
    git(&dest, &["pull", "-q", "--ff-only"]);
    assert!(!dest.join("task/draft").exists());
    assert_eq!(contents(&dest, "archive/draft/versions.json"), bytes);
    assert_eq!(contents(&w, "archive/draft/local/private.md"), "not shared");
    assert!(!dest.join("archive/draft/local").exists());
    assert!(!dest.join("archive/draft/output/image.png").exists());
    let archived = query(&dest, &["task", "show", "draft", "--archived", "--handoff"]);
    assert_eq!(archived["result"]["versions"], *versions);
    rejected(&dest, SAVE);
    query(&dest, &["task", "restore", "draft"]);
    assert_eq!(contents(&dest, RECORD), bytes);
    assert_eq!(query(&dest, SHOW)["result"]["revision"], revision);
}

#[test]
fn snapshot_is_atomic_and_refuses_dirty_unborn_missing_and_conflicting_inputs() {
    let f = Fixture::new();
    let w = setup(&f);
    let sdk = w.join("repos/sdk");
    git(&sdk, &["checkout", "--detach", "-q"]);
    let first = inspect(&w, SAVE, 0);
    assert!(
        first["versions"]["repositories"]["sdk"]
            .get("branch")
            .is_none()
    );
    put(&sdk, "untracked", "unpublished");
    assert!(rejected(&w, SAVE).contains("uncommitted"));
    let zh = rejected(&w, &["task", "snapshot", "draft", "--lang", "zh"]);
    assert!(zh.contains("sdk") && zh.contains("未提交"));
    git(&sdk, &["add", "untracked"]);
    assert!(rejected(&w, SAVE).contains("sdk"));
    git(&sdk, &["commit", "-qm", "ready"]);
    put(&w, "task/draft/.wk-update.lock", "busy");
    assert!(rejected(&w, SAVE).contains(".wk-update.lock"));
    fs::remove_file(w.join("task/draft/.wk-update.lock")).unwrap();
    query(&w, &["task", "update", "draft", "--next", "verify"]);
    let old = first["revision"].as_str().unwrap();
    assert!(rejected(&w, &["task", "snapshot", "draft", "--if-match", old]).contains("stale"));
    query(&w, &["task", "update", "draft", "--task-copies", "sdk"]);
    assert_eq!(inspect(&w, STATUS, 0)[1]["comparison"], "missing");
    rejected(&w, SAVE);
    let copy = w.join("task/draft/repos/sdk");
    fs::create_dir_all(&copy).unwrap();
    git(&copy, &["init", "-q", "-b", "main"]);
    git(
        &copy,
        &[
            "remote",
            "add",
            "origin",
            "https://example.invalid/studio/sdk.git",
        ],
    );
    assert!(rejected(&w, SAVE).contains("HEAD"));
    assert_eq!(query(&w, SHOW)["result"]["versions"], first["versions"]);
}

#[test]
fn invalid_unsafe_or_stale_records_never_become_silent_matches() {
    let f = Fixture::new();
    let w = setup(&f);
    let original = inspect(&w, SAVE, 0)["versions"].clone();
    let text = original.to_string();
    let commit = original["repositories"]["app"]["commit"].as_str().unwrap();
    for invalid in [
        "{".to_owned(),
        text.replace(commit, "abc"),
        text.replace("main", "/private/path"),
        json!([1, original["repositories"]]).to_string(),
        json!({"schemaVersion":1,"repositories":{"app":["studio/app",commit,commit],"sdk":original["repositories"]["sdk"]}}).to_string(),
        text.replace(commit, &"0".repeat(40)),
        text.replace("\"schemaVersion\":1", "\"schemaVersion\":2"),
        text.replace("studio/app", "wrong/app"),
        text.replacen(
            "\"app\":",
            &format!("\"app\":{},\"app\":", original["repositories"]["app"]),
            1,
        ),
        text.replacen("\"base\":", "\"path\":\"private\",\"base\":", 1),
        "x".repeat(65537),
    ] {
        put(&w, RECORD, &invalid);
        let findings = report(&w, 1);
        assert_eq!(findings[0]["code"], "task.versions");
        assert_eq!(findings[0]["path"], RECORD);
        denied(&w, SHOW);
        rejected(&w, STATUS);
        if !invalid.contains("wrong/app") {
            rejected(&w, SAVE);
        }
    }
    put(&w, RECORD, &text);
    query(&w, &["task", "update", "draft", "--repos", "app"]);
    assert_eq!(report(&w, 1)[0]["code"], "task.versions");
    let refreshed = inspect(&w, SAVE, 0);
    assert_eq!(
        refreshed["versions"]["repositories"]
            .as_object()
            .unwrap()
            .len(),
        1
    );
    let outside = f.0.join("outside");
    fs::rename(w.join(RECORD), &outside).unwrap();
    symlink(&outside, w.join(RECORD)).unwrap();
    rejected(&w, SAVE);
    denied(&w, SHOW);
    assert_eq!(report(&w, 1)[0]["code"], "task.versions");
    fs::remove_file(w.join(RECORD)).unwrap();
    put(
        &w,
        "workspace-kit.local.json",
        r#"{"exclude":["versions.json"]}"#,
    );
    rejected(&w, SAVE);
    assert!(report(&w, 0).as_array().unwrap().is_empty());
    query(&w, &["task", "new", "plain"]);
    put(&w, "workspace-kit.local.json", "{}");
    assert!(rejected(&w, &["task", "snapshot", "plain"]).contains("no repositories"));
}

#[test]
fn snapshot_tracks_required_copies_and_detects_dirty_submodules() {
    let f = Fixture::new();
    let w = setup(&f);
    let sdk = w.join("repos/sdk");
    let app = w.join("repos/app");
    let copy = w.join("task/draft/repos/app");
    git(&app, &["clone", "-q", path(&app), path(&copy)]);
    git(
        &copy,
        &[
            "remote",
            "set-url",
            "origin",
            "https://example.invalid/studio/app.git",
        ],
    );
    git(&copy, &["submodule", "add", "-q", path(&sdk), "vendor/sdk"]);
    git(&copy, &["commit", "-qm", "pin submodule"]);
    query(&w, &["task", "update", "draft", "--task-copies", "app"]);
    let recorded = inspect(&w, SAVE, 0);
    let expected = recorded["versions"]["repositories"]["app"]["commit"]
        .as_str()
        .unwrap();
    assert_ne!(expected, git(&app, &["rev-parse", "HEAD"]).trim());
    assert_eq!(expected, git(&copy, &["rev-parse", "HEAD"]).trim());
    put(&copy, "vendor/sdk/tracked", "uncommitted submodule change");
    assert_eq!(inspect(&w, STATUS, 0)[0]["comparison"], "modified");
    assert!(rejected(&w, SAVE).contains("uncommitted"));
}

#[test]
fn initialized_and_example_rules_share_only_selected_material_in_both_areas() {
    let f = Fixture::new();
    let example = f.copy("minimal");
    let w = f.0.join("new");
    fs::create_dir(&w).unwrap();
    query(&w, &["workspace", "init"]);
    assert_eq!(contents(&w, ".gitignore"), contents(&example, ".gitignore"));
    git(&w, &["init", "-q"]);
    for area in ["task", "archive"] {
        let root = w.join(area).join("draft");
        for name in [
            "AGENTS.md",
            "TASK.md",
            "versions.json",
            "docs/readme.md",
            "test/data.csv",
            "output/summary.txt",
        ] {
            put(&root, name, "text");
        }
        for name in [
            "local/private.txt",
            "repos/app/source.rs",
            "docs/video.mp4",
            "test/scan.pdf",
            "output/build.zip",
            "copy.sqlite-wal",
        ] {
            put(&root, name, [0, 255]);
        }
        git(&w, &["add", area]);
        let files = git(&w, &["ls-files", "--", area]);
        assert_eq!(files.lines().count(), 6, "{files}");
        for name in [
            "AGENTS.md",
            "TASK.md",
            "versions.json",
            "docs/readme.md",
            "test/data.csv",
            "output/summary.txt",
        ] {
            assert!(
                files.lines().any(|f| f == format!("{area}/draft/{name}")),
                "{files}"
            );
        }
    }
}
