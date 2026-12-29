//! Execute the CLI offline without Git or a project hook.
use super::*;

pub(super) fn check(root: &Path, cwd: &Path, args: &[&str], code: i32) -> String {
    let before = untouched(root);
    let result = Command::new(candidate())
        .current_dir(cwd)
        .env_clear()
        .env("PATH", "")
        .args(args)
        .output()
        .unwrap();
    assert_eq!(untouched(root), before, "{args:?}");
    assert_eq!(result.status.code(), Some(code), "{args:?} {result:?}");
    assert!(result.stderr.is_empty(), "{args:?} {result:?}");
    String::from_utf8(result.stdout).unwrap()
}

#[test]
fn todo_directory_is_optional_but_must_be_a_real_directory() {
    let f = Fixture::new();
    let root = f.copy("minimal");
    check(&root, &root, &["check"], 0);
    put(&root, "todo", "unexpected file");
    let raw = check(&root, &root, &["check", "--json"], 1);
    let data: Value = serde_json::from_str(&raw).unwrap();
    let issue = &data["result"]["findings"][0];
    assert_eq!(issue["code"], "structure.invalid");
    assert_eq!(issue["path"], "todo");
}

#[test]
fn real_check_is_empty_after_init_archive_restore_and_conditional_edit() {
    let f = Fixture::new();
    let root = &f.0;
    query(root, &["workspace", "init", "--name=Trial", "--id=trial"]);
    query(root, &["task", "new", "main", "--kind=dev"]);
    query(
        root,
        &["task", "new", "child", "--parent=main", "--kind=research"],
    );
    let docs = root.join("task/child/docs");
    fs::create_dir(&docs).unwrap();
    let card = root.join("task/main/TASK.md");
    let mut body = fs::read_to_string(&card).unwrap();
    body.push_str("\n[Proof](docs/proof.bin)\n");
    fs::write(&card, &body).unwrap();
    put(root, "task/main/docs/proof.bin", [0, 255]);
    let revision = query(root, &["task", "show", "main"])["result"]["revision"].clone();
    let clean = || {
        let raw = check(root, &docs, &["check", "--json"], 0);
        assert_eq!(
            serde_json::from_str::<Value>(&raw).unwrap(),
            json!({
                "schemaVersion":2,"version":expected_version(),"workspace":"Trial","workspaceId":"trial","root":root,
                "result":{"ok":true,"findings":[]}
            })
        );
        assert_eq!(check(root, root, &["--lang=zh", "check"], 0), "OK\n");
    };
    clean();
    query(root, &["task", "archive", "main"]);
    assert_eq!(
        fs::read_to_string(root.join("archive/main/TASK.md")).unwrap(),
        body
    );
    clean();
    query(root, &["task", "restore", "main"]);
    query(
        root,
        &[
            "task",
            "update",
            "main",
            "--owner=Lin",
            "--if-match",
            revision.as_str().unwrap(),
        ],
    );
    assert_eq!(
        fs::read(root.join("task/main/docs/proof.bin")).unwrap(),
        [0, 255]
    );
    clean();
}

#[test]
fn report_and_exit_code_are_independent_of_language_and_option_position() {
    let f = Fixture::new();
    let w = f.copy("team");
    put(&w, "AGENTS.md", " \t\n");
    put(
        &w,
        "skills/research-verify/SKILL.md",
        "---\nname: other\ndescription: Notes\n---\n",
    );
    let mut want = vec![
        ("guide.empty", "AGENTS.md"),
        ("skill.name", "skills/research-verify/SKILL.md"),
    ];
    for exit in [0, 1] {
        if exit == 1 {
            fs::remove_file(w.join("domains/research/AGENTS.md")).unwrap();
            want.insert(1, ("discovery.guide", "domains/research/AGENTS.md"));
        }
        for lang in ["zh", "en"] {
            let text = check(&f.0, &w, &["--lang", lang, "check"], exit);
            let raw = check(
                &f.0,
                &f.0,
                &[
                    "--root",
                    w.to_str().unwrap(),
                    "--json",
                    "check",
                    "--lang",
                    lang,
                ],
                exit,
            );
            let envelope: Value = serde_json::from_str(&raw).unwrap();
            assert_eq!(envelope["schemaVersion"], 2);
            assert_eq!(envelope["result"]["ok"], exit == 0);
            let reports = envelope["result"]["findings"].as_array().unwrap();
            assert_eq!(reports.len(), want.len());
            for (r, (code, path)) in reports.iter().zip(&want) {
                let level = if *code == "discovery.guide" {
                    "error"
                } else {
                    "warning"
                };
                assert_eq!(r["level"], level);
                assert_eq!(r["path"], *path);
                assert_eq!(r["code"], *code);
                assert_eq!(r.as_object().unwrap().len(), 5);
                for key in ["message", "suggestion"] {
                    let s = r[key].as_str().unwrap();
                    assert!(!s.is_empty() && text.contains(s));
                }
                assert!(text.contains(&format!("{level} {code} {path} ")));
            }
            assert!(text.contains(if lang == "zh" {
                "指引为空"
            } else {
                "Empty guide"
            }));
        }
    }
}

#[test]
fn rejected_subcommands_help_and_load_errors_never_run_a_check() {
    let f = Fixture::new();
    let w = f.copy("minimal");
    put(&w, "workspace-kit.local.json", "{");
    let before = untouched(&f.0);
    for lang in ["--lang=en", "--lang=zh"] {
        for args in [
            &["check", "run", "ci"][..],
            &["check", "list"],
            &["check", "--git"],
            &["check", "-git=true"],
            &["check", "--git=false"],
        ] {
            let err = run(&w, &[&[lang], args].concat(), false, 1);
            assert!(err.contains("workspace-kit.local.json"), "{err}");
            assert_eq!(before, untouched(&f.0));
        }
        for args in [
            &["check", "run", "ci", "--json"][..],
            &["check", "run"],
            &["check", "list", "ci"],
            &["check", "--git=invalid"],
            &["check", "run", "ci", "--git"],
            &["check", "unknown"],
            &["check", "--lang"],
            &["check", "--root", "--json"],
            &["check", "--dry-run"],
            &["check", "--", "task", "new", "other"],
        ] {
            let err = run(&w, &[&[lang], args].concat(), false, 2);
            assert!(!err.contains("workspace-kit.local.json"));
        }
        let text = run(&w, &[lang, "check", "--help"], false, 0);
        assert!(
            text.contains("wk check [--json]")
                && text.contains(if lang == "--lang=zh" {
                    "离线"
                } else {
                    "offline"
                })
        );
        let error = run(&w, &[lang, "check"], true, 1);
        assert!(error.contains("workspace-kit.local.json"));
    }
    assert_eq!(before, untouched(&f.0));
}

#[test]
fn required_entries_are_reported_but_private_material_and_external_automation_are_ignored() {
    let f = Fixture::new();
    let w = f.copy("minimal");
    put(
        &w,
        "workspace-kit.json",
        json!({"schemaVersion":2,"id":"desk","name":"Desk",
            "checks":{"private":{"description":"Never run","command":["./do-not-run"]}},
            "exclude":["secret","PRIVATE","private.md"]
        })
        .to_string(),
    );
    put(&w, "task/secret/TASK.md", "protected malformed input");
    put(&w, "task/item/AGENTS.md", "Good");
    put(
        &w,
        "task/item/TASK.md",
        "# Plan\n- Kind: dev\n- Status: active\n## Notes\n[a](docs/private.md) [b](docs/pending)\n",
    );
    put(&w, "task/item/docs/PRIVATE.md", "private");
    put(&w, "local/cache", "untouched");
    put(&w, "tools/core/README.md", "README is not a guide");
    let text = check(&f.0, &w, &["check", "--json"], 1);
    for forbidden in ["secret", "PRIVATE", "private.md", "do-not-run", "cache"] {
        assert!(!text.contains(forbidden));
    }
    let v: Value = serde_json::from_str(&text).unwrap();
    let findings = v["result"]["findings"].as_array().unwrap();
    assert_eq!(findings.len(), 2);
    assert_eq!(findings[0]["code"], "discovery.guide");
    assert_eq!(findings[1]["code"], "task.material");
    assert_eq!(findings[1]["path"], "task/item/docs/pending");
}

#[test]
fn visible_material_warnings_follow_each_card_in_both_languages() {
    let f = Fixture::new();
    let w = f.copy("minimal");
    put(
        &w,
        "workspace-kit.local.json",
        r#"{"exclude":["private*"]}"#,
    );
    let body = [
        "# Example",
        "- Status: done",
        "- Kind: general",
        "## Materials",
        "Run `wk` then read [Draft](docs/draft.md) and [again](./docs/draft.md#part).",
        "`[example](docs/sample)` [real](docs/here) [missing](test/fixture) `end`",
        "<!-- [hidden](docs/secret) --> [交付](output/初稿) <!-- more -->",
        "  [source](local/source) [private](local/private-note)",
        "Text only ](docs/no) [remote](https://example.invalid/docs/no)",
        "  > [quote](docs/no)",
        "    [code](docs/no)",
        "[link](docs/link)",
        "[unfinished](docs/草稿，见[定稿](docs/定稿[1].md)[proof](test/file(1))",
    ]
    .join("\n");
    for base in ["task/active", "archive/previous"] {
        put(&w, &format!("{base}/AGENTS.md"), "Read TASK.md");
        put(&w, &format!("{base}/TASK.md"), &body);
        put(&w, &format!("{base}/docs/here"), [0, 255]);
        symlink("here", w.join(base).join("docs/link")).unwrap();
    }
    for (lang, message, suggestion) in [
        (
            "zh",
            "请核对任务卡中的材料引用",
            "修正链接或确认这是计划中的交付物。",
        ),
        (
            "en",
            "Check material reference in TASK.md",
            "Correct the link or confirm this is a planned deliverable.",
        ),
    ] {
        let raw = check(&f.0, &w, &["--lang", lang, "check", "--json"], 0);
        let v: Value = serde_json::from_str(&raw).unwrap();
        assert_eq!(v["schemaVersion"], 2);
        let text = check(&f.0, &w, &["check", "--lang", lang], 0);
        let mut findings = Vec::new();
        let mut lines = String::new();
        for base in ["task/active", "archive/previous"] {
            for name in [
                "docs/draft.md",
                "test/fixture",
                "output/初稿",
                "local/source",
                "docs/link",
                "docs/定稿[1].md",
                "test/file(1)",
            ] {
                let path = format!("{base}/{name}");
                findings.push(json!({"path":path,"level":"warning","code":"task.material",
                    "message":message,"suggestion":suggestion}));
                lines.push_str(&format!(
                    "warning task.material {path} {message}\n   {suggestion}\n"
                ));
            }
        }
        assert_eq!(v["result"], json!({"ok":true, "findings":findings}));
        assert_eq!(text, lines);
    }
}
