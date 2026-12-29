//! Drive the actual Rust executable with an isolated environment and private example copies.
mod support;
use serde_json::{Value, json};
use std::{
    fs, io,
    path::{Path, PathBuf},
    process::Command,
    sync::atomic::{AtomicU64, Ordering},
};
use support::{candidate, expected_version};

#[path = "../../tests/fs.rs"]
mod fixtures;
use fixtures::symlink;
struct Fixture(PathBuf);

impl Fixture {
    fn new() -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let base = std::env::temp_dir().canonicalize().unwrap();
        loop {
            let i = NEXT.fetch_add(1, Ordering::Relaxed);
            let path = base.join(format!("wk-cli-test-{}-{i}", std::process::id()));
            match fixtures::private_directory(&path) {
                Ok(()) => return Self(path),
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
                Err(e) => panic!("temporary directory: {e}"),
            }
        }
    }

    fn copy(&self, example: &str) -> PathBuf {
        fn copy_tree(src: &Path, dest: &Path) {
            fs::create_dir(dest).unwrap();
            for entry in fs::read_dir(src).unwrap() {
                let entry = entry.unwrap();
                if matches!(
                    entry.file_name().to_str(),
                    Some(".git" | "local" | "repos" | "workspace-kit.local.json")
                ) {
                    continue;
                }
                let path = dest.join(entry.file_name());
                let kind = entry.file_type().unwrap();
                if kind.is_dir() {
                    copy_tree(&entry.path(), &path);
                } else {
                    assert!(kind.is_file());
                    fs::copy(entry.path(), path).unwrap();
                }
            }
        }
        let src = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../examples")
            .join(example);
        let dest = self.0.join(example);
        copy_tree(&src, &dest);
        dest
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn run(cwd: &Path, args: &[&str], json: bool, exit: i32) -> String {
    let mut cmd = Command::new(candidate());
    cmd.current_dir(cwd)
        .env_clear()
        .env("WK_LANG", "en")
        .env("PATH", cwd.join("empty-path"));
    if json {
        cmd.arg("--json");
    }
    let result = cmd.args(args).output().unwrap();
    let stdout = String::from_utf8(result.stdout).unwrap();
    let stderr = String::from_utf8(result.stderr).unwrap();
    assert_eq!(
        result.status.code(),
        Some(exit),
        "{args:?} {stdout} {stderr}"
    );
    assert!(!stdout.contains("%!") && !stderr.contains("%!"));
    if exit == 0 {
        assert!(stderr.is_empty(), "{args:?} {stderr}");
        stdout
    } else {
        assert!(stdout.is_empty() && !stderr.is_empty(), "{args:?} {stdout}");
        stderr
    }
}

fn query(cwd: &Path, args: &[&str]) -> Value {
    let value: Value = serde_json::from_str(&run(cwd, args, true, 0)).unwrap();
    assert_eq!(value["schemaVersion"], 2);
    assert_eq!(value["version"], expected_version());
    assert!(value["workspace"].is_string() && value.get("result").is_some());
    value
}

fn ids(v: &Value) -> Vec<&str> {
    v["result"]
        .as_array()
        .unwrap()
        .iter()
        .map(|row| row["id"].as_str().unwrap())
        .collect()
}

fn put(root: &Path, name: &str, bytes: impl AsRef<[u8]>) {
    let path = root.join(name);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, bytes).unwrap();
}

#[test]
fn all_example_roots_and_every_directory_resolve_with_their_own_identity() {
    fn visit(root: &Path, cwd: &Path, id: &str) {
        let view = query(cwd, &[]);
        assert_eq!(view["workspaceId"], id);
        assert_eq!(view["root"], json!(root));
        let rel = cwd.strip_prefix(root).unwrap().to_str().unwrap();
        assert_eq!(
            view["result"]["location"],
            if rel.is_empty() {
                ".".to_owned()
            } else {
                rel.replace(std::path::MAIN_SEPARATOR, "/")
            }
        );
        assert!(view["result"]["rules"].is_array());
        assert!(view["result"]["entries"].is_array());
        assert!(view["result"]["commands"].is_array());
        for item in fs::read_dir(cwd).unwrap() {
            let child = item.unwrap();
            if child.file_type().unwrap().is_dir() {
                visit(root, &child.path(), id);
            }
        }
    }
    let f = Fixture::new();
    let org = f.copy("organization");
    for (root, id, tasks) in [
        (f.copy("minimal"), "starter", 0),
        (f.copy("team"), "team-zh", 3),
        (f.copy("team-en"), "team-en", 3),
        (org.join("company-root"), "orchard", 2),
        (org.join("app-workspace"), "orchard-app", 2),
        (org.join("design-workspace"), "orchard-design", 1),
        (org.join("content-workspace"), "orchard-content", 1),
    ] {
        visit(&root, &root, id);
        let list = query(&root, &["task", "list"]);
        assert_eq!(ids(&list).len(), tasks);
        assert!(list.get("incomplete").is_none());
        let archive = query(&root, &["task", "list", "--archived"]);
        assert_eq!(archive["result"], json!([]));
        let explicit = query(&f.0, &["--root", root.to_str().unwrap()]);
        assert_eq!(explicit["result"]["scope"], "workspace");
        assert_eq!(explicit["workspaceId"], id);
        assert!(explicit["result"].get("task").is_none());
        assert!(
            explicit["result"]["entries"]
                .as_array()
                .unwrap()
                .contains(&json!("context/"))
        );
        let flag = format!("--root={}", root.display());
        assert_eq!(run(&f.0, &[&flag, "check"], false, 0), "OK\n");
        assert_eq!(
            query(&f.0, &[&flag, "check"])["result"],
            json!({"ok":true,"findings":[]})
        );
    }
    let links = query(&org.join("company-root"), &["workspace", "list"]);
    assert_eq!(
        ids(&links),
        ["orchard-app", "orchard-content", "orchard-design"]
    );
    for row in links["result"].as_array().unwrap() {
        assert_eq!(row["state"], "verified");
        assert_eq!(row["located"], true);
        assert_eq!(row["mapped"], false);
    }
    let copy = query(&org.join("app-workspace/task/resize"), &[]);
    let repo = &copy["result"]["repositories"][0];
    assert_eq!(repo["taskCopy"], true);
    assert_eq!(repo["state"], "unavailable");
    assert_eq!(repo["path"], "");
}

#[test]
fn valid_language_flags_on_either_side_of_task_list_have_identical_results() {
    let f = Fixture::new();
    let root = f.copy("team");
    for (lang, label) in [("zh", "待评审"), ("en", "review")] {
        for json in [true, false] {
            let leading = run(&root, &["--lang", lang, "task", "list"], json, 0);
            let trailing = run(&root, &["task", "list", "--lang", lang], json, 0);
            assert_eq!(leading, trailing);
            if !json {
                assert!(leading.contains(&format!("[{label}] first-review")));
            }
        }
        let archived = query(&root, &["task", "list", "--archived", "--lang", lang]);
        assert_eq!(archived["result"], json!([]));
    }
    for bad in ["", "xx"] {
        assert!(run(&root, &["task", "list", "--lang", bad], true, 2).contains("--lang"));
    }
}

#[test]
fn all_filters_are_conjunctive_and_archive_reads_are_explicit() {
    let f = Fixture::new();
    let root = f.copy("team");
    let docs = root.join("task/first-review/docs");
    let args = [
        "task",
        "list",
        "--domain",
        "research",
        "--parent",
        "first-review",
        "--status=planned",
        "--kind",
        "research",
        "--query",
        "OuRC",
    ];
    assert_eq!(ids(&query(&docs, &args)), ["sources"]);
    let domain = query(&docs, &["task", "list", "--domain=research"]);
    assert_eq!(ids(&domain), ["first-review", "sources"]);
    assert!(domain.get("validCount").is_none());
    assert_eq!(
        ids(&query(&docs, &["task", "list", "--query", "第一期"])),
        ["first-review"]
    );
    assert!(ids(&query(&docs, &["task", "list", "--query", "未经批准"])).is_empty());
    fs::create_dir(root.join("archive")).unwrap();
    fs::rename(root.join("task/welcome"), root.join("archive/welcome")).unwrap();
    let archived = query(&docs, &["task", "list", "--archived", "--status=done"]);
    assert_eq!(ids(&archived), ["welcome"]);
    assert_eq!(archived["result"][0]["archived"], true);
    assert_eq!(archived["result"][0]["path"], "archive/welcome/TASK.md");
    let detail = query(&docs, &["task", "show", "welcome", "--archived"]);
    let handoff = query(
        &docs,
        &["task", "show", "welcome", "--archived", "--handoff"],
    );
    assert!(detail["result"]["body"].is_string());
    assert_eq!(detail["result"]["revision"], handoff["result"]["revision"]);
    assert!(handoff["result"].get("body").is_none() && handoff["result"]["handoff"].is_array());
    run(&docs, &["task", "show", "--archived"], true, 2);
    run(&docs, &["task", "show", "welcome"], true, 1);
    run(&docs, &["--root", "../../..", "task", "show"], true, 1);
}

#[test]
fn git_and_workspace_boundaries_stop_implicit_discovery() {
    let f = Fixture::new();
    let root = f.copy("team-en");
    let task = root.join("task/first-review");
    let docs = task.join("docs");
    let child = docs.join("sub");
    fs::create_dir(&child).unwrap();
    put(&root, "task/first-review/docs/AGENTS.md", "Guide");
    let view = query(&child, &[]);
    assert_eq!(view["result"]["scope"], "task");
    assert_eq!(
        view["result"]["rules"].as_array().unwrap().last().unwrap(),
        "task/first-review/docs/AGENTS.md"
    );
    fs::remove_file(task.join("AGENTS.md")).unwrap();
    let zh = query(&child, &["--lang", "zh"]);
    assert_eq!(
        zh["result"]["warnings"][0],
        "statat task/first-review/AGENTS.md: no such file or directory"
    );
    put(&docs, ".git", "gitdir: unseen");
    run(&child, &["task", "list"], true, 1);
    let alias = f.0.join("alias");
    symlink(&root, &alias).unwrap();
    let explicit = query(&child, &["--root", alias.to_str().unwrap()]);
    assert_eq!(explicit["root"], json!(root));
    assert_eq!(explicit["result"]["location"], ".");
    assert!(explicit["result"].get("task").is_none());
    put(
        &docs,
        "workspace-kit.json",
        r#"{"schemaVersion":2,"id":"inner","name":"Inner"}"#,
    );
    assert_eq!(query(&child, &[])["workspaceId"], "inner");
    put(&docs, "workspace-kit.json", "{");
    assert!(run(&child, &[], true, 1).contains("workspace-kit.json"));
}

#[test]
fn inventory_preserves_parser_reasons_and_first_failing_path() {
    let f = Fixture::new();
    let root = f.copy("minimal");
    let card = "# Sample\n- Kind: custom\n- Status: active\n";
    let problems = [
        ("alias", "- 当前状态：进行中", "duplicate field status"),
        (
            "primary",
            "- Domain: science\n- Related: science",
            "duplicate primary domain",
        ),
        (
            "copy",
            "- Task Copies: ink",
            r#"task copy "ink" must be declared in Repos"#,
        ),
        (
            "dup",
            "- Repos: paper,paper",
            r#"invalid or duplicate reference "paper""#,
        ),
        ("bad", "- Parent: X", r#"invalid ID "X""#),
        (
            "indent",
            "    - Owner: unsigned",
            r#"ambiguous indented field "owner" in task header"#,
        ),
        (
            "comment",
            "<!-- unfinished",
            "unclosed comment in task header",
        ),
        (
            "inline",
            "- Owner: X <!-- hint -->",
            "ambiguous comment in task header",
        ),
        (
            "domain",
            "- Domain: unknown",
            "domain unknown: statat domains: no such file or directory",
        ),
        (
            "parent",
            "- Parent: alias",
            r#"missing or invalid parent "alias": task/alias/TASK.md: duplicate field status"#,
        ),
        (
            "absent",
            "- Parent: lost",
            r#"missing or invalid parent "lost": statat archive: no such file or directory"#,
        ),
    ];
    for (id, extra, _) in problems {
        put(&root, &format!("task/{id}/AGENTS.md"), "Guide");
        put(
            &root,
            &format!("task/{id}/TASK.md"),
            format!("{card}{extra}\n"),
        );
    }
    put(&root, "task/ok/TASK.md", card);
    put(&root, "task/ok/AGENTS.md", "Guide");
    put(
        &root,
        "task/encoding/TASK.md",
        b"# Sample\n- Kind: custom\n- Status: active\n## Goal\n\xff",
    );
    put(&root, "task/private-draft/TASK.md", "not visible");
    put(
        &root,
        "workspace-kit.local.json",
        r#"{"exclude":["pri[uv]ate-draft"]}"#,
    );
    for lang in ["en", "zh"] {
        let list = query(&root, &["task", "list", "--query", "none", "--lang", lang]);
        assert_eq!(list["result"], json!([]));
        assert_eq!(list["incomplete"], true);
        assert_eq!(list["validCount"], 1);
        assert_eq!(list["invalidCount"], problems.len() + 1);
        let warnings = list["warnings"].as_array().unwrap();
        assert_eq!(warnings.len(), problems.len() + 2);
        for (id, _, reason) in problems {
            let expected = json!(format!("task/{id}/TASK.md: {reason}"));
            assert!(warnings.contains(&expected), "{expected} {warnings:?}");
        }
        let encoding = if lang == "zh" {
            "task/encoding/TASK.md：文件需使用 UTF-8 编码且不超过 16 MiB"
        } else {
            "task/encoding/TASK.md: expected UTF-8 within 16 MiB"
        };
        assert!(warnings.contains(&json!(encoding)));
        assert!(!list.to_string().contains("private-draft"));
    }
    fs::create_dir(root.join("domains")).unwrap();
    fs::create_dir_all(root.join("archive/lost")).unwrap();
    let list = query(&root, &["task", "list"]);
    let warnings = list["warnings"].to_string();
    assert!(warnings.contains("statat domains/unknown:"));
    assert!(warnings.contains("statat archive/lost/TASK.md:"));
}

#[test]
fn find_returns_global_matches_and_partial_diagnostics_without_task_counts() {
    let f = Fixture::new();
    let root = f.copy("team");
    let scope = root.join("domains/publishing");
    assert_eq!(
        ids(&query(&scope, &["find", "分母"])),
        ["research-verify", "common-ratio"]
    );
    for (kind, expected) in [
        ("domain", vec!["publishing", "research"]),
        ("skill", vec!["research-verify"]),
        ("tool", vec!["common-ratio"]),
    ] {
        let result = query(&scope, &["find", "--kind", kind]);
        assert_eq!(ids(&result), expected);
        assert!(result.get("incomplete").is_none());
    }
    put(&root, "skills/missing/file", "body");
    put(
        &root,
        "skills/absent-plan/SKILL.md",
        "---\nname: absent-plan\ndescription: Shared\n---\n",
    );
    let shared = query(&scope, &["find", "absent-plan", "--kind=skill"]);
    assert_eq!(ids(&shared), ["absent-plan"]);
    assert!(shared["result"][0].get("domain").is_none());
    let partial = query(&scope, &["find", "nomatch", "--kind=skill", "--lang=zh"]);
    assert_eq!(partial["result"], json!([]));
    assert_eq!(partial["incomplete"], true);
    assert!(partial.get("validCount").is_none() && partial.get("invalidCount").is_none());
    assert_eq!(
        partial["warnings"],
        json!(["skills/missing/SKILL.md 文件或目录不存在：skills/missing/SKILL.md"])
    );
    let view = query(&scope, &[]);
    assert!(view.get("warnings").is_none());
    assert_eq!(
        view["result"]["warnings"][0],
        "Some capabilities were skipped. Run wk check."
    );
    put(
        &root,
        "workspace-kit.local.json",
        r#"{"exclude":["missing","absent-*"]}"#,
    );
    assert!(query(&scope, &["find"]).get("incomplete").is_none());
}

#[test]
fn argument_errors_and_filter_errors_use_separate_exit_codes_and_channels() {
    let f = Fixture::new();
    let root = f.copy("minimal");
    for flag in ["--query", "--parent", "--kind", "--domain", "--status"] {
        let error = run(&root, &["task", "list", flag, "", "--lang=zh"], true, 2);
        assert!(error.contains(flag) && error.contains("不能为空"));
    }
    for args in [
        &["task", "list", "--bad"][..],
        &["task", "list", "--archived=maybe"],
        &["find", "--kind=bad"],
        &["find", "--kind", "skill", "query"],
        &["find", "a", "b"],
        &["workspace", "list", "--archived"],
        &["task", "list", "--root="],
    ] {
        run(&root, args, true, 2);
    }
    for (lang, expected) in [("en", "invalid status"), ("zh", "无效的状态")] {
        let error = run(
            &root,
            &["task", "list", "--status", "impossible", "--lang", lang],
            true,
            1,
        );
        assert!(error.contains(expected) && error.contains("impossible"));
    }
}

#[test]
fn configuration_diagnostics_identify_shared_or_local_source_field_and_limit() {
    let f = Fixture::new();
    let root = f.copy("minimal");
    let shared = "workspace-kit.json";
    let local = "workspace-kit.local.json";
    let original = fs::read(root.join(shared)).unwrap();
    for file in [shared, local] {
        for (text, en, zh) in [
            ("{".to_owned(), "unexpected EOF", "JSON"),
            (r#"{"badField":true}"#.to_owned(), "badField", "badField"),
            (r#"{"exclude":["["]}"#.to_owned(), "exclude", "exclude"),
            ("{} []".to_owned(), "trailing", "多余"),
            (" ".repeat((64 << 10) + 1), "64 KiB", "64 KiB"),
        ] {
            put(&root, file, text);
            for (lang, expected) in [("en", en), ("zh", zh)] {
                let err = run(&root, &["--lang", lang, "task", "list"], true, 1);
                assert!(err.contains(file) && err.contains(expected), "{err}");
                assert!(!err.contains("task card") && !err.contains("任务卡"));
            }
        }
        put(&root, shared, &original);
    }
    fs::remove_file(root.join(local)).unwrap();
    for (key, field) in [
        ("repositories", json!({"draft":"invalid"})),
        ("links", json!({"draft":{"id":"starter","path":"../self"}})),
        ("checks", json!({"draft":{"command":["unused"]}})),
    ] {
        let mut value: Value = serde_json::from_slice(&original).unwrap();
        value[key] = field;
        put(&root, shared, value.to_string());
        for lang in ["en", "zh"] {
            let err = run(&root, &["find", "--lang", lang], true, 1);
            assert!(err.contains(shared) && err.contains("draft"), "{err}");
        }
    }
    put(&root, shared, &original);
    symlink(root.join(shared), root.join(local)).unwrap();
    assert!(
        run(&root, &["find"], true, 1).contains("workspace-kit.local.json: expected regular file")
    );
}

#[path = "queries/lifecycle.rs"]
mod lifecycle;

#[path = "queries/boundaries.rs"]
mod boundaries;

#[path = "queries/todo.rs"]
mod todo;
