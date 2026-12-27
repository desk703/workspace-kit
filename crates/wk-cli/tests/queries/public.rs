//! Persistent black-box scenarios. Every assertion is against an isolated copy
//! and the selected executable. This module does not import the implementation.
use super::check::check;
use super::*;

fn contents(root: &Path, name: &str) -> String {
    fs::read_to_string(root.join(name)).unwrap()
}
fn denied(root: &Path, args: &[&str]) {
    let before = snapshot(root);
    run(root, args, true, 1);
    assert_eq!(snapshot(root), before, "{args:?}");
}
fn report(root: &Path, exit: i32) -> Value {
    let raw = check(root, root, &["check", "--json"], exit);
    let data: Value = serde_json::from_str(&raw).unwrap();
    assert_eq!(data["schemaVersion"], 2);
    assert_eq!(data["result"]["ok"], exit == 0);
    data["result"]["findings"].clone()
}
fn contains(value: &Value, want: &str) -> bool {
    value.as_array().unwrap().contains(&json!(want))
}

#[test]
fn authorization_surfaces_and_non_authorizing_examples() {
    let f = Fixture::new();
    let root = &f.0;
    query(root, &["workspace", "init"]);
    query(root, &["task", "new", "parent"]);
    query(
        root,
        &[
            "task", "new", "child", "--kind", "dev", "--parent", "parent",
        ],
    );
    put(
        root,
        "task/parent/TASK.md",
        "# Parent\n- Kind: dev\n- Status: active\n## Scope and authorization\nParent can publish\n",
    );
    let file = "task/child/TASK.md";
    let long = format!("Editing approved. {} No release.", "x".repeat(1700));
    let verify = |section: &str, want: &str| {
        let card = format!(
            "# Draft\n- Kind: dev\n- Status: active\n- Parent: parent\n- Next: Implement and publish\n## 目标\nCheck facts\n{section}\n## Current work\nDraft ready\n"
        );
        put(root, file, &card);
        let before = untouched(root);
        for cwd in ["task/child", "task/child/docs"] {
            let cwd = root.join(cwd);
            for (lang, label, unknown) in [
                ("zh", "范围与授权 ", "尚未确认"),
                ("en", "Scope and authorization ", "Unconfirmed"),
            ] {
                for args in [
                    &["--lang", lang][..],
                    &["task", "show", "--handoff", "--lang", lang],
                ] {
                    let human = run(&cwd, args, false, 0);
                    let raw = run(&cwd, args, true, 0);
                    let result = &serde_json::from_str::<Value>(&raw).unwrap()["result"];
                    let expected = if want.is_empty() { unknown } else { want };
                    assert_eq!(result["authorization"], want, "{section}");
                    assert!(human.contains(&format!("{label}{expected}\n")), "{human}");
                    assert_eq!(result["goal"], "Check facts");
                    assert_eq!(result["current"], "Draft ready");
                    assert_eq!(result["task"]["next"], "Implement and publish");
                    assert_eq!(result["task"]["parentId"], "parent");
                    assert_eq!(result["revision"].as_str().unwrap().len(), 64);
                    if want.is_empty() {
                        assert!(
                            result["warnings"]
                                .to_string()
                                .to_lowercase()
                                .contains(&unknown.to_lowercase())
                        );
                    }
                    for forbidden in [
                        "Parent can publish",
                        "<!--",
                        "Local edits only.",
                        "允许修改文案。",
                        "May edit the article.",
                        "可改稿。",
                    ] {
                        assert!(
                            !raw.contains(forbidden) && !human.contains(forbidden),
                            "{section}"
                        );
                    }
                }
            }
        }
        assert_eq!(contents(root, file), card);
        assert_eq!(before, untouched(root));
    };
    let en = "Scope and authorization";
    let zh = "范围与授权";
    for (heading, text, want) in [
        (
            zh,
            "允许修改文案。\n<!-- begin -->只能改本地草稿，禁止发布。<!-- end -->",
            "",
        ),
        (
            en,
            "Local edits only.\n<!-- begin -->Do not publish.<!-- end -->",
            "",
        ),
        (zh, "仅调研，禁止修改。", "仅调研，禁止修改。"),
        (en, "<!-- hint -->\nResearch only.", "Research only."),
        (
            en,
            "May edit the article.\n\n    ## Example heading\n\nDo not publish.",
            "",
        ),
        (zh, "可改稿。\n\n\t## 示例\n\n禁止发布。", ""),
        (
            zh,
            "仅可修改 `draft.md`，不得发布。",
            "仅可修改 `draft.md`，不得发布。",
        ),
        (zh, "", ""),
        (en, long.as_str(), ""),
        (
            zh,
            "Local edits only.\n## Scope and authorization\nDo not edit.",
            "",
        ),
    ] {
        verify(&format!("## {heading}\n{text}"), want);
    }
    for example in [
        "    ## 范围与授权\n    允许直接发布。",
        "\t## 范围与授权\n\t允许直接发布。",
        "  ## 范围与授权\n  允许直接发布。",
        "~~~\n    ~~~\n## 范围与授权\n允许直接发布。\n## End\n~~~",
        "~~~\n \t~~~\n## 范围与授权\n允许直接发布。\n## End\n~~~",
    ] {
        let card = format!(
            "# Review\n- Kind: dev\n- Status: active\n## Goal\nCheck this example.\n\n{example}\n\n## Current work\nAwaiting review.\n"
        );
        put(root, file, &card);
        for cwd in ["task/child", "task/child/docs"] {
            let cwd = root.join(cwd);
            for (lang, warning) in [("en", "Authorization unconfirmed"), ("zh", "授权尚未确认")]
            {
                for args in [
                    &["--lang", lang][..],
                    &["task", "show", "--handoff", "--lang", lang],
                ] {
                    let out = run(&cwd, args, false, 0);
                    let raw = run(&cwd, args, true, 0);
                    assert_eq!(
                        serde_json::from_str::<Value>(&raw).unwrap()["result"]["authorization"],
                        ""
                    );
                    assert!(out.contains(warning) && raw.contains(warning) && out.contains(file));
                    assert!(!out.contains("允许直接发布") && !raw.contains("允许直接发布"));
                }
            }
        }
        assert_eq!(contents(root, file), card);
    }
}

#[test]
fn review_preserves_original_authorization_progress_and_nested_git_boundaries() {
    let f = Fixture::new();
    let w = f.copy("team");
    let here = w.join("task/first-review/docs");
    let before = untouched(&f.0);
    let view = &query(&here, &[])["result"];
    let full = &query(&here, &["task", "show"])["result"];
    let hand = &query(&here, &["task", "show", "--handoff"])["result"];
    assert_eq!(view["task"]["id"], "first-review");
    assert_eq!(view["task"]["status"], "review");
    assert!(contains(&view["rules"], "task/first-review/AGENTS.md"));
    for item in [
        "skills/",
        "domains/publishing/AGENTS.md",
        "domains/research/AGENTS.md",
    ] {
        assert!(contains(&view["entries"], item));
    }
    let body = contents(&here, "../TASK.md");
    assert_eq!(full["body"], body);
    assert_eq!(full["revision"].as_str().unwrap().len(), 64);
    assert_eq!(view["revision"], full["revision"]);
    assert_eq!(hand["revision"], full["revision"]);
    assert_eq!(view["authorization"], hand["authorization"]);
    assert_eq!(view["current"], hand["current"]);
    for (k, v) in [
        ("authorization", "不得发布"),
        ("current", "draft.md"),
        ("goal", "比例"),
    ] {
        assert!(hand[k].as_str().unwrap().contains(v));
    }
    assert_eq!(before, untouched(&f.0));
    let progress = "- 已核对\n  - 口径待确认";
    put(
        &here,
        "../TASK.md",
        format!(
            "{}## 本轮工作\n{progress}\n",
            body.split_once("## 本轮工作").unwrap().0
        ),
    );
    let detail = &query(&here, &["task", "show", "--handoff"])["result"];
    assert_eq!(detail["authorization"], view["authorization"]);
    assert!(
        query(&here, &["task", "show"])["result"]["body"]
            .as_str()
            .unwrap()
            .contains(progress)
    );
    if detail["current"] != progress {
        assert!(!detail["warnings"].as_array().unwrap().is_empty());
        println!("OBSERVE: nested progress needs the original card");
    }
    fs::create_dir(here.join(".git")).unwrap();
    run(&here, &[], false, 1);
    assert_eq!(
        query(&here, &["--root", w.to_str().unwrap()])["result"]["scope"],
        "workspace"
    );
}

#[test]
fn two_processes_require_the_winning_revision_before_retry() {
    let f = Fixture::new();
    let root = f.copy("team");
    let here = root.join("task/first-review/docs");
    let original = query(&here, &["task", "show"]);
    let rev = original["result"]["revision"].as_str().unwrap();
    let expected = ["Ada", "Lin"].map(|owner| {
        query(&here, &["task", "update", "--owner", owner, "--dry-run"])["result"]["body"].clone()
    });
    let gate = std::sync::Barrier::new(2);
    let results = std::thread::scope(|scope| {
        let jobs = ["Ada", "Lin"].map(|owner| {
            scope.spawn(|| {
                gate.wait();
                Command::new(candidate())
                    .env_clear()
                    .current_dir(&here)
                    .args([
                        "--lang",
                        "en",
                        "task",
                        "update",
                        "--owner",
                        owner,
                        "--if-match",
                        rev,
                    ])
                    .output()
                    .unwrap()
            })
        });
        jobs.map(|j| j.join().unwrap())
    });
    let winner = usize::from(!results[0].status.success());
    let loser = 1 - winner;
    assert!(results[winner].status.success() && results[winner].stderr.is_empty());
    assert_eq!(results[loser].status.code(), Some(1));
    let err = String::from_utf8_lossy(&results[loser].stderr);
    assert!(
        err.contains("stale revision") || err.contains(".wk-write.lock"),
        "{err}"
    );
    let current = query(&here, &["task", "show"]);
    let latest = current["result"]["revision"].as_str().unwrap();
    assert_ne!(latest, rev);
    let names = ["Ada", "Lin"];
    assert_eq!(current["result"]["task"]["owner"], names[winner]);
    assert_eq!(current["result"]["body"], expected[winner]);
    let before = snapshot(&root);
    run(
        &here,
        &["task", "update", "--owner", names[loser], "--if-match", rev],
        false,
        1,
    );
    assert_eq!(before, snapshot(&root));
    query(
        &here,
        &[
            "task",
            "update",
            "--owner",
            names[loser],
            "--if-match",
            latest,
        ],
    );
    assert_eq!(
        query(&here, &["task", "show"])["result"]["task"]["owner"],
        names[loser]
    );
}

fn one_issue(w: &Path, level: &str, code: &str, path: &str) {
    let exit = i32::from(level == "error");
    for lang in ["en", "zh"] {
        let raw = check(w, w, &["check", "--json", "--lang", lang], exit);
        let v: Value = serde_json::from_str(&raw).unwrap();
        assert_eq!(v["result"]["ok"], exit == 0);
        let issues = v["result"]["findings"].as_array().unwrap();
        assert_eq!(issues.len(), 1, "{raw}");
        let item = &issues[0];
        assert_eq!(item["code"], code);
        assert_eq!(item["path"], path);
        assert_eq!(item["level"], level);
        for key in ["message", "suggestion"] {
            assert!(!item[key].as_str().unwrap().is_empty());
        }
    }
}

#[test]
fn article_template_preserves_guides_hints_and_future_materials() {
    for case in ["future", "inline", "protected", "escape"] {
        let f = Fixture::new();
        let w = f.copy("team");
        let src = w.join("templates/task/article");
        let mut card = contents(&src, "TASK.md");
        match case {
            "protected" => put(
                &w,
                "workspace-kit.local.json",
                r#"{"exclude":["brief.md"]}"#,
            ),
            "escape" => put(&src, "directories.txt", "../../side\n"),
            "future" => card.push_str("\n[结论](docs/final.md)\n"),
            _ => card.push_str("\nExample: `[report](docs/later.md)`\n"),
        }
        put(&src, "TASK.md", card);
        put(&src, "AGENTS.md", "提交给编辑审阅");
        put(&src, "docs/brief.md", "提纲 <task-id>");
        let args = ["task", "new", "summer", "--kind", "article"];
        let before = snapshot(&f.0);
        if matches!(case, "protected" | "escape") {
            denied(&w, &args);
            report(&w, 1);
            assert_eq!(before, snapshot(&f.0));
            continue;
        }
        assert_eq!(
            query(&w, &["task", "templates", "article"])["result"]["source"],
            "templates/task/article"
        );
        assert_eq!(before, snapshot(&f.0));
        query(&w, &args);
        assert_eq!(contents(&w, "task/summer/docs/brief.md"), "提纲 summer");
        assert!(contents(&w, "task/summer/AGENTS.md").contains("编辑审阅"));
        if case == "future" {
            one_issue(&w, "warning", "task.material", "task/summer/docs/final.md");
            put(&w, "task/summer/docs/final.md", "ready");
        }
        assert_eq!(report(&w, 0), json!([]));
    }
}

#[test]
fn every_template_output_is_checked_before_creation() {
    let args = ["task", "new", "review", "--kind", "article"];
    for bad in [
        "docs",
        "repos",
        "test",
        "local",
        "output",
        "repo",
        "repos/extra",
        "excluded",
        "generated",
    ] {
        let f = Fixture::new();
        let w = f.copy("team");
        let src = w.join("templates/task/article");
        let directories = match bad {
            "excluded" => {
                put(&w, "workspace-kit.local.json", r#"{"exclude":["private"]}"#);
                "docs/private\n"
            }
            "generated" => {
                put(
                    &w,
                    "workspace-kit.local.json",
                    r#"{"exclude":[".gitignore"]}"#,
                );
                "local/cache\n"
            }
            "repos/extra" => "repos/extra/src\n",
            file => {
                put(&src, file, "file");
                ""
            }
        };
        put(&src, "directories.txt", directories);
        one_issue(&w, "error", "template.invalid", "templates/task/article");
        denied(&w, &["task", "templates", "article"]);
        denied(&w, &args);
    }
    let f = Fixture::new();
    let w = f.copy("minimal");
    put(&w, "workspace-kit.local.json", r#"{"exclude":["local"]}"#);
    assert_eq!(report(&w, 0), json!([]));
    denied(&w, &["task", "templates", "dev"]);
    denied(&w, &["task", "new", "review", "--kind", "dev"]);
    for team in ["team", "team-en"] {
        let w = f.copy(team);
        let guide = contents(&w, "templates/task/article/AGENTS.md");
        let t = &query(&w, &["task", "templates", "article"])["result"];
        assert!(t["instructions"].as_str().unwrap().contains(&guide));
        assert!(contains(&t["directories"], "local"));
        query(&w, &args);
        assert!(contents(&w, "task/review/AGENTS.md").contains(&guide));
        assert_eq!(contents(&w, "task/review/local/.gitignore"), "*\n");
        assert_eq!(report(&w, 0), json!([]));
    }
}

#[test]
fn large_inventory_filters_and_checks_are_read_only() {
    let f = Fixture::new();
    let w = f.copy("team");
    let mut want = Vec::new();
    for i in 0..200 {
        let id = format!("case-{i:03}");
        let status = if i % 2 == 1 {
            want.push(id.clone());
            "active"
        } else {
            "blocked"
        };
        let folder = w.join("task").join(&id);
        put(
            &folder,
            "TASK.md",
            format!("# {id}\n- Kind: dev\n- Status: {status}\n- Parent: first-review\n"),
        );
        put(&folder, "AGENTS.md", "Read TASK.md");
    }
    let before = snapshot(&w);
    assert_eq!(ids(&query(&w, &["task", "list"])).len(), 203);
    let rows = query(
        &w,
        &[
            "task",
            "list",
            "--parent",
            "first-review",
            "--status",
            "active",
            "--kind",
            "dev",
            "--query",
            "CASE",
        ],
    );
    let mut got = ids(&rows);
    got.sort_unstable();
    assert_eq!(want, got);
    report(&w, 0);
    assert_eq!(before, snapshot(&w));
}

#[test]
fn links_recheck_local_identity_and_exclusions_apply_to_all_sources() {
    let f = Fixture::new();
    let w = f.copy("organization").join("company-root");
    let targets = [f.copy("minimal"), f.copy("team")];
    let before = targets.each_ref().map(|p| snapshot(p));
    query(&w, &["workspace", "link", "notes", "../../minimal"]);
    for (path, state) in [
        ("../../minimal", "verified"),
        ("../../team", "mismatch"),
        ("../missing", "unavailable"),
    ] {
        put(
            &w,
            "workspace-kit.local.json",
            json!({"links":{"notes":path}}).to_string(),
        );
        let list = query(&w, &["workspace", "list"]);
        let rows = list["result"].as_array().unwrap();
        assert_eq!(rows.len(), 4);
        assert!(
            rows.iter()
                .any(|l| l["name"] == "notes" && l["mapped"] == true && l["state"] == state)
        );
        if state != "verified" {
            report(&w, 1);
        }
    }
    put(&w, "workspace-kit.local.json", r#"{"exclude":["local-*"]}"#);
    query(&w, &["workspace", "unlink", "notes"]);
    assert_eq!(
        query(&w, &["workspace", "list"])["result"]
            .as_array()
            .unwrap()
            .len(),
        3
    );
    assert_eq!(before, targets.each_ref().map(|p| snapshot(p)));
    for id in ["private", "tmp-one", "local-only"] {
        denied(&w, &["task", "new", id]);
        let folder = w.join("task").join(id);
        put(
            &folder,
            "TASK.md",
            "# Secret\n- Kind: general\n- Status: planned\n",
        );
        put(&folder, "AGENTS.md", "private");
        denied(&w, &["task", "show", id]);
    }
    assert_eq!(ids(&query(&w, &["task", "list"])).len(), 2);
    query(&w, &["repo", "add", "api", "fixture/api"]);
    denied(&w, &["repo", "remove", "api"]);
}

#[test]
fn edits_filter_related_domains_and_preserve_every_unrelated_byte() {
    let f = Fixture::new();
    let w = f.copy("team");
    for opt in ["--domain", "--parent", "--repos", "--task-copies", "--kind"] {
        denied(&w, &["task", "new", "bad", opt, "missing"]);
    }
    query(&w, &["task", "new", "audit", "--owner", "Ada"]);
    query(
        &w,
        &[
            "task",
            "update",
            "audit",
            "--parent",
            "first-review",
            "--domain",
            "research",
            "--related",
            "publishing",
        ],
    );
    for status in ["active", "blocked", "review", "done"] {
        query(&w, &["task", "update", "audit", "--status", status]);
        let list = query(
            &w,
            &[
                "task",
                "list",
                "--domain",
                "publishing",
                "--parent",
                "first-review",
                "--status",
                status,
                "--query",
                "AUD",
            ],
        );
        assert_eq!(ids(&list), ["audit"]);
        let row = &list["result"][0];
        assert_eq!(row["owner"], "Ada");
        assert_eq!(row["domain"], "research");
        assert_eq!(row["status"], status);
        assert_eq!(row["relatedDomains"], json!(["publishing"]));
    }
    denied(&w, &["task", "update", "audit", "--status", "shipped"]);
    let file = "task/audit/TASK.md";
    let body = "\u{feff}# Example\r\n- 类型：general\r\n<!--\r\n- 当前状态：已完成\r\n-->\r\n- 当前状态：计划中\r\n## 记录\r\n- 当前状态：受阻\r\n[review](../first-review/TASK.md)\r\n";
    put(&w, file, body);
    query(&w, &["task", "update", "audit", "--status", "active"]);
    assert_eq!(contents(&w, file), body.replacen("计划中", "进行中", 1));
    let hand = &query(&w, &["task", "show", "audit", "--handoff"])["result"];
    assert!(hand["task"].get("parentId").is_none());
    assert_eq!(hand["authorization"], "");
    assert!(contains(&hand["related"], "../first-review/TASK.md"));
    for extra in ["- Status: active", "    - Task Copies: web"] {
        put(
            &w,
            file,
            format!("# Audit\n- Kind: dev\n- Status: planned\n{extra}\n## Note\n"),
        );
        denied(&w, &["task", "update", "audit", "--status", "active"]);
    }
}

#[test]
fn removal_waits_until_the_last_reference_is_released() {
    for source in ["template", "protected", "active", "archive"] {
        let f = Fixture::new();
        let w = f.copy("minimal");
        query(&w, &["repo", "add", "client", "orchard/client"]);
        if matches!(source, "template" | "protected") {
            put(
                &w,
                "templates/task/release/TASK.md",
                "# Release <task-id>\n- Status: planned\n- Repos: client\n- Task Copies: client\n",
            );
            if source == "protected" {
                put(&w, "workspace-kit.local.json", r#"{"exclude":["release"]}"#);
            }
        } else {
            query(&w, &["task", "new", "plan", "--repos", "client"]);
            if source == "archive" {
                query(&w, &["task", "archive", "plan"]);
            }
        }
        denied(&w, &["repo", "remove", "client"]);
        if source == "template" {
            query(&w, &["task", "new", "probe", "--kind", "release"]);
        }
        if source == "archive" {
            query(&w, &["task", "restore", "plan"]);
            query(&w, &["task", "update", "plan", "--repos", ""]);
            query(&w, &["repo", "remove", "client"]);
            report(&w, 0);
        }
    }
}

#[path = "checkouts.rs"]
mod checkouts;
#[path = "discovery.rs"]
mod discovery;
#[path = "guide.rs"]
mod guide;
