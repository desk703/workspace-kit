use super::*;

fn workspace() -> Fixture {
    let f = Fixture::new();
    query(&f.0, &["workspace", "init", "--id=studio", "--lang=zh"]);
    f
}

#[test]
fn team_scopes_and_bilingual_capability_filters() {
    let f = Fixture::new();
    for (name, keys) in [
        ("team", ["发布权限", "原始资料", "分母", "人群"]),
        (
            "team-en",
            ["PERMISSIONS", "verification", "SURVEY", "percentage with"],
        ),
    ] {
        let w = f.copy(name);
        let before = snapshot(&w);
        for (dir, scope) in [
            (".", "workspace"),
            ("task", "tasks"),
            ("task/first-review/docs", "task"),
            ("task/welcome", "task"),
            ("domains/research", "domain"),
        ] {
            let v = &query(&w.join(dir), &[])["result"];
            assert_eq!(v["scope"], scope);
            assert_eq!(v.get("task").is_some(), scope == "task");
            if dir == "task/welcome" {
                assert!(!v.to_string().contains("first-review"));
            }
            if dir.ends_with("docs") {
                assert!(!v["current"].as_str().unwrap().is_empty());
                assert!(
                    v.to_string().contains("domains/research/AGENTS.md")
                        && !v.to_string().contains("75%")
                );
            }
        }
        let here = w.join("task/first-review/docs");
        let found = query(&here, &["find"]);
        assert_eq!(
            ids(&found),
            ["publishing", "research", "research-verify", "common-ratio"]
        );
        let all = &found["result"];
        assert_eq!(all[2]["domain"], "research");
        assert_eq!(all[2]["path"], "skills/research-verify/SKILL.md");
        assert_eq!(all[3]["domain"].as_str().unwrap_or(""), "");
        assert_eq!(all[3]["path"], "tools/common-ratio/AGENTS.md");
        let v = &query(&here, &[])["result"];
        assert!(contains(&v["commands"], "wk find"));
        assert_eq!(&v["capabilities"], all);
        for (i, key) in keys.into_iter().enumerate() {
            assert_eq!(
                query(
                    &here,
                    &["find", key, "--kind", all[i]["kind"].as_str().unwrap()]
                )["result"],
                json!([all[i]])
            );
        }
        assert_eq!(
            query(&here, &["find", "research", "--kind", "tool"])["result"],
            json!([])
        );
        let out = run(&here, &["find", "--kind", "tool"], false, 0);
        assert!(out.contains("tools/common-ratio/AGENTS.md") && !out.contains("SKILL.md"));
        run(&here, &["find", "--kind", "script"], true, 2);
        run(&here, &["find", "extra", "argument"], false, 2);
        assert_eq!(before, snapshot(&w));
    }
}

#[test]
fn invalid_capabilities_repair_from_errors_through_warnings() {
    let f = workspace();
    let w = &f.0;
    for (file, data) in [
        ("domains/order/AGENTS.md", "---\ndescription: Order\n---"),
        (
            "tools/order-detail/AGENTS.md",
            "---\ndescription: Read orders.\n---",
        ),
        ("skills/order-debug/README.md", "wrong entry point"),
        ("tools/common-legacy/README.md", "wrong entry point"),
        ("tools/Bad/AGENTS.md", "bad id"),
    ] {
        put(w, file, data);
    }
    let issues = report(w, 1);
    assert_eq!(issues.as_array().unwrap().len(), 3);
    for part in [
        "skills/order-debug/SKILL.md",
        "tools/common-legacy/AGENTS.md",
        "Bad",
    ] {
        assert!(issues.to_string().contains(part));
    }
    let v = query(w, &["find"]);
    assert_eq!(v["incomplete"], true);
    assert_eq!(v["warnings"].as_array().unwrap().len(), 3);
    assert_eq!(ids(&v), ["order", "order-detail"]);
    run(w, &["find"], false, 0);
    run(w, &[], false, 0);
    fs::rename(w.join("tools/Bad"), w.join("tools/review")).unwrap();
    put(
        w,
        "skills/order-debug/SKILL.md",
        "---\nname: order-debug\n---\n",
    );
    put(w, "tools/common-legacy/AGENTS.md", "");
    let warnings = report(w, 0);
    assert_eq!(warnings.as_array().unwrap().len(), 3);
    for item in warnings.as_array().unwrap() {
        assert_eq!(item["level"], "warning");
        assert_eq!(item["code"], "discovery.description");
        assert!(!item["suggestion"].as_str().unwrap().is_empty());
        let file = item["path"].as_str().unwrap();
        put(
            w,
            file,
            format!(
                "---\n{}description: Valid entry\n---\n{}",
                if file.starts_with("skills/") {
                    "name: order-debug\n"
                } else {
                    ""
                },
                contents(w, file)
            ),
        );
    }
    assert_eq!(report(w, 0), json!([]));
    assert_eq!(ids(&query(w, &["find"])).len(), 5);
}

#[test]
fn a_standalone_skill_is_shared_and_a_tool_still_requires_its_prefix() {
    let f = workspace();
    let w = &f.0;
    put(
        w,
        "skills/pdf-extract/SKILL.md",
        "---\nname: pdf-extract\ndescription: >-\n  Extract\n  PDF tables\nlicense: MIT\nmetadata:\n  author: Studio\n---\nRead references/notes.md\n",
    );
    put(w, "skills/pdf-extract/references/notes.md", "unindexed");
    let before = untouched(w);
    for lang in ["en", "zh"] {
        let found = query(
            w,
            &["find", "PDF tables", "--kind", "skill", "--lang", lang],
        );
        assert_eq!(ids(&found), ["pdf-extract"]);
        assert!(found["result"][0].get("domain").is_none());
        assert_eq!(found["result"][0]["description"], "Extract PDF tables");
        assert!(found.get("incomplete").is_none());
    }
    assert_eq!(report(w, 0), json!([]));
    assert_eq!(untouched(w), before);
    put(
        w,
        "tools/pdf-extract/AGENTS.md",
        "---\ndescription: Extract tables.\n---",
    );
    one_issue(w, "error", "capability.unknown-domain", "tools/pdf-extract");
    put(
        w,
        "domains/pdf/AGENTS.md",
        "---\ndescription: PDF files.\n---",
    );
    assert_eq!(report(w, 0), json!([]));
    for kind in ["tool", "skill"] {
        let found = query(w, &["find", "--kind", kind]);
        assert_eq!(found["result"][0]["domain"], "pdf");
    }
}

#[test]
fn missing_domain_and_misspelled_tool_have_separate_repairs() {
    let f = workspace();
    let w = &f.0;
    put(w, "domains/design/notes.md", "private details");
    put(
        w,
        "tools/desgn-review/AGENTS.md",
        "---\ndescription: Review details\n---",
    );
    for lang in ["en", "zh"] {
        let raw = check(w, w, &["check", "--json", "--lang", lang], 1);
        let v: Value = serde_json::from_str(&raw).unwrap();
        assert_eq!(v["result"]["ok"], false);
        let rows = v["result"]["findings"].as_array().unwrap();
        assert_eq!(rows.len(), 2);
        for (code, file) in [
            ("discovery.guide", "domains/design/AGENTS.md"),
            ("capability.unknown-domain", "tools/desgn-review"),
        ] {
            let item = rows.iter().find(|r| r["code"] == code).unwrap();
            assert_eq!(item["level"], "error");
            assert_eq!(item["path"], file);
            for key in ["message", "suggestion"] {
                assert!(!item[key].as_str().unwrap().is_empty());
            }
        }
    }
    put(
        w,
        "domains/design/AGENTS.md",
        "---\ndescription: Interface design\n---",
    );
    fs::rename(w.join("tools/desgn-review"), w.join("tools/design-review")).unwrap();
    assert_eq!(report(w, 0), json!([]));
    let hits = query(w, &["find", "design"]);
    assert_eq!(ids(&hits), ["design", "design-review"]);
    assert_eq!(hits["result"][1]["domain"], "design");
}

#[test]
fn empty_guides_and_skill_name_show_a_single_repairable_warning() {
    for (file, body, code) in [
        ("AGENTS.md", "", "guide.empty"),
        (
            "task/first-review/AGENTS.md",
            " \t\n\u{3000}",
            "guide.empty",
        ),
        ("archive/past/AGENTS.md", "\r\n", "guide.empty"),
        (
            "skills/research-verify/SKILL.md",
            "---\nname: 'other'\ndescription: Review\n---\n",
            "skill.name",
        ),
    ] {
        let f = Fixture::new();
        let w = f.copy("team");
        if file.starts_with("archive/") {
            query(&w, &["task", "new", "past"]);
            query(&w, &["task", "archive", "past"]);
        }
        let original = contents(&w, file);
        put(&w, file, body);
        let before = snapshot(&w);
        one_issue(&w, "warning", code, file);
        if code == "skill.name" {
            let v = query(&w, &["find", "--kind", "skill"]);
            assert_eq!(ids(&v), ["research-verify"]);
            assert_eq!(v["result"][0]["description"], "Review");
        }
        assert_eq!(before, snapshot(&w));
        put(&w, file, original);
        assert_eq!(report(&w, 0), json!([]));
    }
}

#[test]
fn version_custom_classifications_and_registry_are_discoverable() {
    let f = workspace();
    let w = &f.0;
    for arg in ["prime", "inspect", "subtask", "search", "workflow", "init"] {
        run(w, &[arg], false, 2);
    }
    run(w, &["task", "templates"], true, 2);
    run(w, &["task", "templates", "dev"], false, 2);
    let v: Value = serde_json::from_str(&run(w, &["version"], true, 0)).unwrap();
    assert_eq!(v["schemaVersion"], 2);
    assert_eq!(v["result"], expected_version());
    let before = snapshot(w);
    run(w, &["task", "new", "bad", "--kind="], true, 2);
    assert_eq!(before, snapshot(w));
    for invalid in ["../x", "bad.kind", &"x".repeat(81)] {
        denied(w, &["task", "new", "bad", "--kind", invalid]);
    }
    for kind in [
        "missing",
        "general",
        "dev",
        "debug",
        "research",
        "article",
        "prd",
        "custom_v2",
    ] {
        query(w, &["task", "new", kind, "--kind", kind]);
        let mut actual = fs::read_dir(w.join("task").join(kind))
            .unwrap()
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .collect::<Vec<_>>();
        actual.sort();
        assert_eq!(actual, ["AGENTS.md", "TASK.md"]);
        assert_eq!(ids(&query(w, &["task", "list", "--kind", kind])), [kind]);
    }
    query(w, &["repo", "add", "editor", "org/editor"]);
    query(w, &["task", "new", "work", "--repos", "editor"]);
    assert_eq!(
        query(w, &["repo", "path", "editor", "--task", "work"])["result"],
        json!(w.join("repos/editor"))
    );
    denied(w, &["repo", "remove", "editor"]);
    fs::remove_file(w.join("task/work/AGENTS.md")).unwrap();
    assert!(report(w, 1).to_string().contains("task/work/AGENTS.md"));
}

#[test]
fn missing_selected_task_copy_is_visible_until_explicitly_released() {
    let f = workspace();
    let w = &f.0;
    query(w, &["repo", "add", "web", "team/web"]);
    denied(w, &["task", "new", "bad", "--task-copies", "web"]);
    query(
        w,
        &["task", "new", "draft", "--repos", "web", "--lang", "zh"],
    );
    query(w, &["task", "update", "draft", "--task-copies", "web"]);
    let task = w.join("task/draft");
    let body = contents(&task, "TASK.md")
        .replace("## 目标", "## 目标\n查明失败原因")
        .replace("## 范围与授权", "## 范围与授权\n仅调研，不得改代码。");
    put(&task, "TASK.md", body);
    for args in [&[][..], &["task", "show", "--handoff"]] {
        let v = query(&task, args);
        assert_eq!(v["workspaceId"], "studio");
        assert_eq!(v["result"]["task"]["taskCopies"], json!(["web"]));
        assert_eq!(v["result"]["goal"], "查明失败原因");
        assert_eq!(v["result"]["authorization"], "仅调研，不得改代码。");
    }
    denied(&task, &["repo", "path", "web"]);
    denied(
        &task,
        &["repo", "path", "web", "--root", w.to_str().unwrap()],
    );
    let rows = query(&task, &["repo", "status"]);
    let row = &rows["result"][0];
    assert_eq!(rows["result"].as_array().unwrap().len(), 1);
    assert_eq!(row["state"], "unavailable");
    assert_eq!(row["taskCopy"], true);
    assert!(row.get("branch").is_none());
    check(w, &task, &["check", "--git", "--json"], 1);
    query(&task, &["task", "update", "--task-copies", ""]);
    assert_eq!(
        query(&task, &["repo", "path", "web"])["result"],
        json!(w.join("repos/web"))
    );
}

#[test]
fn invalid_inventory_stays_visible_despite_filters_and_blocks_removal() {
    for issue in [
        "missing-card",
        "missing-guide",
        "bad-state",
        "duplicate",
        "cycle",
        "orphan",
        "partial",
    ] {
        let f = workspace();
        let w = &f.0;
        query(w, &["repo", "add", "demo", "example/demo"]);
        for id in ["valid", "bad"] {
            query(w, &["task", "new", id]);
        }
        let file = "task/bad/TASK.md";
        let header = "# Bad\n- Kind: dev\n- Status: active\n";
        match issue {
            "missing-card" => fs::rename(w.join(file), w.join("backup")).unwrap(),
            "missing-guide" => fs::rename(w.join("task/bad/AGENTS.md"), w.join("guide")).unwrap(),
            "bad-state" => put(w, file, header.replace("active", "unknown")),
            "duplicate" => {
                put(w, "archive/bad/TASK.md", header);
                put(w, "archive/bad/AGENTS.md", "Guide");
            }
            "cycle" => put(w, file, format!("{header}- Parent: bad\n")),
            "orphan" => put(w, file, format!("{header}- Parent: absent\n")),
            _ => put(w, file, "# Broken\n"),
        }
        let out = report(w, 1).to_string();
        assert!(out.contains("/bad/") || out.contains("archive/bad"));
        for keyword in ["", "valid", "nothing"] {
            let v = if keyword.is_empty() {
                query(w, &["task", "list"])
            } else {
                query(w, &["task", "list", "--query", keyword])
            };
            assert_eq!(v["incomplete"], true);
            assert_eq!(v["validCount"], 1);
            assert_eq!(v["invalidCount"], 1);
            assert_eq!(v["warnings"].as_array().unwrap().len(), 1);
            if issue == "partial" {
                assert!(v["warnings"].to_string().contains("task/bad/TASK.md"));
            }
            if keyword == "nothing" {
                assert_eq!(v["result"], json!([]));
            } else {
                assert_eq!(ids(&v), ["valid"]);
            }
        }
        denied(w, &["repo", "remove", "demo"]);
        if issue == "partial" {
            query(w, &["task", "new", "another"]);
            for (args, n) in [
                (&["task", "list"][..], 2),
                (&["task", "list", "--query", "valid"], 1),
            ] {
                let v = query(w, args);
                assert_eq!(v["validCount"], 2);
                assert_eq!(v["invalidCount"], 1);
                assert_eq!(v["warnings"].as_array().unwrap().len(), 1);
                assert_eq!(ids(&v).len(), n);
                assert_eq!(ids(&v).contains(&"another"), n == 2);
            }
        }
    }
}

#[test]
fn organization_handoff_routes_receipt_only_to_the_receiving_card() {
    let f = Fixture::new();
    let org = f.copy("organization");
    let company = org.join("company-root");
    let here = company.join("task/check-title");
    let request = &query(&here, &[])["result"];
    assert_eq!(request["task"]["parentId"], "preview");
    assert!(
        request["authorization"]
            .as_str()
            .unwrap()
            .contains("不改稿")
    );
    let links = query(&here, &["workspace", "list"]);
    let target = links["result"]
        .as_array()
        .unwrap()
        .iter()
        .find(|l| l["id"] == "orchard-content" && l["state"] == "verified")
        .unwrap();
    let content = target["path"].as_str().unwrap();
    let title = Path::new(content).join("task/title");
    let v = &query(&title, &[])["result"];
    assert_eq!(v["task"]["id"], "title");
    assert!(v["current"].as_str().unwrap().contains("v2"));
    assert!(
        v["authorization"]
            .as_str()
            .unwrap()
            .contains("不得改设计稿")
    );
    let links = query(&title, &["workspace", "list"]);
    assert_eq!(ids(&links), ["orchard-design"]);
    assert_eq!(links["result"][0]["state"], "verified");
    let design = Path::new(links["result"][0]["path"].as_str().unwrap());
    let before = snapshot(design);
    assert!(query(design, &[])["result"].get("task").is_none());
    let d = &query(design, &["task", "show", "layout", "--handoff"])["result"];
    assert!(d["current"].as_str().unwrap().contains("output/title.md"));
    assert_ne!(v["authorization"], d["authorization"]);
    let spec = contents(
        design
            .join(d["task"]["path"].as_str().unwrap())
            .parent()
            .unwrap(),
        "output/title.md",
    );
    assert!(spec.contains("v2") && spec.contains("十个全角字"));
    let receipt = "回报协调组：按 layout v2 核对标题";
    query(
        design,
        &[
            "--root",
            content,
            "task",
            "update",
            "title",
            "--next",
            receipt,
            "--if-match",
            v["revision"].as_str().unwrap(),
        ],
    );
    let got = &query(
        &company,
        &["--root", content, "task", "show", "title", "--handoff"],
    )["result"];
    assert_eq!(got["task"]["next"], receipt);
    assert_eq!(got["authorization"], v["authorization"]);
    assert_eq!(got["root"], content);
    query(
        &company,
        &[
            "task",
            "update",
            "check-title",
            "--status",
            "review",
            "--if-match",
            request["revision"].as_str().unwrap(),
        ],
    );
    assert_eq!(before, snapshot(design));
    assert_eq!(
        query(&company, &["task", "show", "preview"])["result"]["task"]["status"],
        "active"
    );
}

#[test]
fn description_warnings_share_the_code_but_explain_the_right_rule() {
    let f = workspace();
    let w = &f.0;
    put(w, "domains/shop/AGENTS.md", "No header");
    put(w, "tools/shop-export/AGENTS.md", "No header");
    put(
        w,
        "skills/shop-review/SKILL.md",
        "---\nname: shop-review\n---",
    );
    for (lang, single, yaml) in [
        ("en", "4096 bytes", "1024 characters"),
        ("zh", "4096 字节", "1024 字符"),
    ] {
        let raw = check(w, w, &["check", "--json", "--lang", lang], 0);
        let data: Value = serde_json::from_str(&raw).unwrap();
        let rows = data["result"]["findings"].as_array().unwrap();
        assert_eq!(rows.len(), 3);
        for (file, hint) in [
            ("domains/shop/AGENTS.md", single),
            ("tools/shop-export/AGENTS.md", single),
            ("skills/shop-review/SKILL.md", yaml),
        ] {
            let row = rows.iter().find(|r| r["path"] == file).unwrap();
            assert_eq!(row["code"], "discovery.description");
            assert_eq!(row["level"], "warning");
            assert!(row["suggestion"].as_str().unwrap().contains(hint), "{row}");
        }
    }
}
