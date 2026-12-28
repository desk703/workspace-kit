//! Check the public API on isolated examples with real filesystem changes.
use super::*;
use serde_json::json;

fn inspect(s: &Sandbox) -> Validation {
    let before = s.snapshot();
    let result = Workspace::open(&s.root()).unwrap().check().unwrap();
    assert_eq!(before, s.snapshot());
    assert_eq!(
        result.ok(),
        result.findings.iter().all(|f| f.issue.is_warning())
    );
    result
}

fn expect(s: &Sandbox, want: &[(&str, &str)]) {
    let report = inspect(s);
    let rows = report
        .findings
        .iter()
        .map(|f| (f.issue.code(), f.path.as_str()))
        .collect::<Vec<_>>();
    assert_eq!(rows, want, "{report:?}");
}

#[test]
fn check_is_explicit_repeatable_and_revalidates_the_open_location() {
    let s = Sandbox::new();
    let ws = s.open();
    assert!(ws.check().unwrap().findings.is_empty());
    s.put(
        "AGENTS.md",
        format!("{}{}", " ".repeat(8191), "\u{3000}".repeat(5000)),
    );
    s.put("task/draft/AGENTS.md", " \r\n");
    let report = ws.check().unwrap();
    assert!(report.ok());
    assert_eq!(report.findings.len(), 2);
    assert!(
        report
            .findings
            .iter()
            .all(|f| matches!(f.issue, CheckIssue::EmptyGuide))
    );
    s.put("AGENTS.md", format!("{}x", " ".repeat(8191)));
    s.put("task/draft/AGENTS.md", "Use this guide");
    assert!(ws.check().unwrap().findings.is_empty());
    s.put("task/draft/docs/.git", "nested");
    assert!(matches!(ws.check(), Err(Error::Conflict)));
    let root = Workspace::open(&s.root()).unwrap();
    s.local(json!({"exclude":["private"]}));
    assert!(matches!(root.check(), Err(Error::Conflict)));
}

#[test]
fn standard_skills_keep_yaml_and_resources_without_a_matching_domain() {
    let s = Sandbox::new();
    let path = "skills/pdf-extract/SKILL.md";
    let header = format!(
        "---\r\nname: 'pdf-extract'\r\nmetadata:\r\n  author: Editorial\r\n  notes: '{}'\r\nlicense: MIT\r\nallowed-tools: Read\r\ncompatibility: Linux\r\ndescription: >-\r\n  {}\r\n  Search multiline descriptions.\r\n---\r\nNever index this body.",
        "x".repeat(4200),
        "长".repeat(130)
    );
    s.put(path, &header);
    s.put("skills/pdf-extract/assets/image", [0xff]);
    s.put("skills/pdf-extract/scripts/example", "never run");
    s.put("skills/pdf-extract/references/notes", "private reference");
    expect(&s, &[]);
    let ws = s.open();
    let search = ws
        .find(Some(CapabilityKind::Skill), "search multiline")
        .unwrap();
    assert!(search.issues.is_empty());
    assert_eq!(search.items.len(), 1);
    let item = &search.items[0];
    assert_eq!(item.domain, "");
    assert_eq!(item.description, format!("{}…", "长".repeat(119)));
    assert!(ws.find(None, "this body").unwrap().items.is_empty());
    assert!(ws.find(None, "private reference").unwrap().items.is_empty());
    assert_eq!(fs::read_to_string(s.root().join(path)).unwrap(), header);
    s.guide("domains/pdf", "PDF");
    assert_eq!(ws.find(None, "pdf-extract").unwrap().items[0].domain, "pdf");
    s.put(
        "skills/提取-数据/SKILL.md",
        "---\nname: 提取-数据\ndescription: |\n  提取\n  数据\n---\n",
    );
    expect(&s, &[]);
    assert_eq!(ws.find(None, "数据").unwrap().items.len(), 1);
}

#[test]
fn skill_names_compare_normalized_text_but_preserve_directory_paths() {
    let s = Sandbox::new();
    let id = "cafe\u{301}";
    let path = format!("skills/{id}/SKILL.md");
    let bytes = "---\nname: ' café '\ndescription: Brewing notes\n---\n";
    s.put(&path, bytes);
    expect(&s, &[]);
    for query in [id, "café", "CAFÉ"] {
        let result = s.open().find(Some(CapabilityKind::Skill), query).unwrap();
        assert!(result.issues.is_empty());
        assert_eq!(result.items.len(), 1);
        let item = &result.items[0];
        assert_eq!(item.path, format!("skills/{}/SKILL.md", item.id));
        assert_eq!(
            fs::read_to_string(s.root().join(&item.path)).unwrap(),
            bytes
        );
    }
    s.guide("domains/pdf", "Documents");
    s.guide("skills/ｐｄｆ-extract", "Tables");
    let result = s.open().find(None, "pdf-extract").unwrap();
    assert_eq!(result.items.len(), 1);
    assert_eq!(result.items[0].domain, "pdf");
    assert_eq!(result.items[0].id, "ｐｄｆ-extract");
    assert!(
        s.open()
            .find(Some(CapabilityKind::Domain), "ｐｄｆ")
            .unwrap()
            .items
            .is_empty()
    );
    expect(&s, &[]);
}

#[test]
fn ambiguous_skill_ids_keep_all_visible_paths_and_respect_exclusions() {
    let s = Sandbox::new();
    for id in ["pdf", "ｐｄｆ", "ｐdf"] {
        s.guide(&format!("skills/{id}"), "Documents");
    }
    let report = inspect(&s);
    assert!(report.ok());
    assert_eq!(report.findings.len(), 3);
    assert!(
        report
            .findings
            .iter()
            .all(|f| matches!(f.issue, CheckIssue::AmbiguousSkill))
    );
    let result = s.open().find(None, "pdf").unwrap();
    assert_eq!(result.issues.len(), 3);
    assert_eq!(result.items.len(), 3);
    for item in result.items {
        assert!(
            result
                .issues
                .iter()
                .any(|issue| matches!(issue, Issue::AmbiguousSkill(path) if path == &item.path))
        );
    }
    assert!(
        s.open()
            .view()
            .unwrap()
            .warnings
            .contains(&Warning::AmbiguousSkills)
    );
    s.local(json!({"exclude":["ｐｄｆ","ｐdf"]}));
    expect(&s, &[]);
    let result = s.open().find(None, "ｐｄｆ").unwrap();
    assert!(result.issues.is_empty());
    assert_eq!(result.items.len(), 1);
    assert_eq!(result.items[0].id, "pdf");
}

#[test]
fn skill_scalars_keep_their_spelling_and_host_extensions_remain_discoverable() {
    let s = Sandbox::new();
    let path = "skills/0x10/SKILL.md";
    let header = "name: 0x10\ndescription: 1.00\nmetadata:\n  version: 1.0\n  enabled: true";
    s.put(path, format!("---\n{header}\n---\n"));
    expect(&s, &[]);
    for extension in [
        "host-field: true",
        "compatiblity: Linux",
        "compatibility: [Linux]",
        "allowed-tools: [Read]",
        "license: [MIT]",
    ] {
        s.put(path, format!("---\n{header}\n{extension}\n---\n"));
        expect(&s, &[("skill.metadata", path)]);
        let result = s.open().find(None, "1.00").unwrap();
        assert_eq!(result.items.len(), 1);
        assert_eq!(result.items[0].id, "0x10");
        assert_eq!(result.items[0].description, "1.00");
    }
}

#[test]
fn check_rejects_missing_entries_and_diagnoses_invalid_or_legacy_skill_headers() {
    let s = Sandbox::new();
    let path = "skills/pdf-extract/SKILL.md";
    s.put("skills/pdf-extract/README.md", "not an entry");
    expect(&s, &[("discovery.guide", path)]);
    assert!(!s.open().find(None, "none").unwrap().issues.is_empty());
    for (header, code) in [
        ("description: good", "skill.name"),
        ("name: other\ndescription: good", "skill.name"),
        ("name: [other]\ndescription: good", "skill.name"),
        ("name: pdf-extract", "discovery.description"),
        (
            "name: pdf-extract\ndescription: ' '",
            "discovery.description",
        ),
        (
            "name: pdf-extract\ndescription: [bad]",
            "discovery.description",
        ),
        (
            "name: pdf-extract\ndescription: x\nmetadata: {key: [bad]}",
            "skill.metadata",
        ),
        (
            "name: pdf-extract\ndescription: x\ncompatibility: ''",
            "skill.metadata",
        ),
        (
            "name: other\nname: pdf-extract\ndescription: ok",
            "skill.metadata",
        ),
        ("name: pdf-extract\ndescription: [", "skill.metadata"),
    ] {
        s.put(path, format!("---\n{header}\n---\n"));
        expect(&s, &[(code, path)]);
        assert_eq!(s.open().find(None, "pdf-extract").unwrap().items.len(), 1);
    }
    for extra in [0, 1] {
        s.put(
            path,
            format!(
                "---\nname: pdf-extract\ndescription: {}\ncompatibility: {}\n---",
                "稿".repeat(1024 + extra),
                "a".repeat(500 + extra)
            ),
        );
        if extra == 0 {
            expect(&s, &[]);
        } else {
            expect(
                &s,
                &[("discovery.description", path), ("skill.metadata", path)],
            );
        }
    }
    s.put(path, format!("---\n{}\n---", "a".repeat(1 << 20)));
    expect(&s, &[("skill.metadata", path)]);
    s.guide("skills/pdf-extract", "okay");
    s.guide("skills/legacy_id", "legacy");
    s.guide("skills/bad--name", "legacy");
    s.guide(&format!("skills/{}", "a".repeat(65)), "legacy");
    let report = inspect(&s);
    assert!(report.ok());
    assert_eq!(report.findings.len(), 3);
    assert!(
        report
            .findings
            .iter()
            .all(|f| f.issue.code() == "skill.name")
    );
}

#[test]
fn invalid_directory_missing_guide_and_unknown_tool_are_independent() {
    let s = Sandbox::new();
    s.put("tools/unknown-review/AGENTS.md", "ignored");
    s.put("domains/bad ID/AGENTS.md", "ignored");
    s.put("domains/good/.hidden", "not guidance");
    expect(
        &s,
        &[
            ("discovery.directory", "domains"),
            ("discovery.guide", "domains/good/AGENTS.md"),
            ("capability.unknown-domain", "tools/unknown-review"),
            ("discovery.description", "tools/unknown-review/AGENTS.md"),
        ],
    );
}

#[test]
fn tool_association_and_entry_are_independent_without_leaking_into_previews() {
    let s = Sandbox::new();
    let folder = "tools/payment-export";
    let entry = "tools/payment-export/AGENTS.md";
    let domain = ("capability.unknown-domain", folder);
    let missing = ("discovery.guide", entry);
    s.put("tools/payment-export/README.md", "not an entry");
    s.guide("domains/research", "Research");
    expect(&s, &[domain, missing]);
    for ws in [
        s.open(),
        Workspace::discover(&s.root().join("domains/research")).unwrap(),
    ] {
        let view = ws.view().unwrap();
        assert!(!view.warnings.contains(&Warning::SkippedCapabilities));
        let result = ws.find(Some(CapabilityKind::Tool), "").unwrap();
        assert!(result.items.is_empty());
        assert_eq!(result.issues.len(), 2);
    }
    fs::create_dir(s.root().join(entry)).unwrap();
    expect(&s, &[domain, missing]);
    fs::remove_dir(s.root().join(entry)).unwrap();
    s.guide(folder, "Export payments");
    expect(&s, &[domain]);
    assert!(s.open().find(None, "payments").unwrap().items.is_empty());
    s.local(json!({"exclude":["payment-export"]}));
    expect(&s, &[]);
    assert!(s.open().find(None, "").unwrap().issues.is_empty());
    s.local(json!({}));
    s.guide("domains/payment", "Payments");
    expect(&s, &[]);
    assert_eq!(
        s.open()
            .find(Some(CapabilityKind::Tool), "")
            .unwrap()
            .items
            .len(),
        1
    );
    fs::remove_file(s.root().join(entry)).unwrap();
    expect(&s, &[missing]);
}

#[test]
fn references_cross_areas_and_layout_is_checked_only_for_an_active_valid_task() {
    let s = Sandbox::new();
    s.card("task/draft", "- Parent: prior");
    s.card("archive/prior", "- Parent: draft");
    expect(
        &s,
        &[
            ("task.reference", TASK),
            ("task.reference", "archive/prior/TASK.md"),
        ],
    );
    s.card("archive/prior", "");
    s.put("archive/prior/repo/a", "ignored");
    s.put("task/draft/repo/a", "unconfirmed");
    expect(&s, &[("task.structure", "task/draft/repos")]);
    s.local(json!({"exclude":["repo","unconfirmed"]}));
    s.put("task/draft/repos/unconfirmed/a", "ignored");
    expect(&s, &[]);
    s.put("task/draft/repos/other/a", "undeclared");
    expect(&s, &[("task.structure", "task/draft/repos")]);
    s.shared(json!({"repositories":{"other":"owner/other"}}));
    s.card("task/draft", "- Repos: other\n- Task Copies: other");
    expect(&s, &[]);
    s.card("archive/draft", "");
    s.put("archive/draft/output", "wrong type");
    expect(
        &s,
        &[
            ("task.structure", "archive/draft"),
            ("task.structure", "archive/draft/output"),
        ],
    );
}

#[test]
fn material_links_are_local_deduplicated_and_never_follow_links() {
    let s = Sandbox::new();
    s.local(json!({"exclude":["private"]}));
    s.put(TASK,format!("{CARD}\n{}",[
        "[a](docs/future) [b](./docs/future#again) [c](./test/check) [d](local/data) [e](output/linked)",
        "[inline](docs/ignore) `[example](docs/hidden)`","> [quote](docs/qu)","    [code](docs/code)",
        "~~~","[f](docs/fenced)","~~~","<!--","[hidden](docs/comment)","-->",
        "[path](docs/../gone) [x](external/future) [y](https://example.invalid) [z](docs/x?a)",
        "[private](docs/private/confidential) [outside](../other/docs/a)"
    ].join("\n")));
    s.put("task/draft/local/data", [0, 255]);
    s.put("task/draft/output/target", "keep");
    symlink("target", s.root().join("task/draft/output/linked")).unwrap();
    expect(
        &s,
        &[
            ("task.material", "task/draft/docs/future"),
            ("task.material", "task/draft/test/check"),
            ("task.material", "task/draft/output/linked"),
            ("task.material", "task/draft/docs/ignore"),
        ],
    );
}

#[test]
fn check_skips_protected_aliases_and_sanitizes_denied_references() {
    let s = Sandbox::new();
    s.card("task/PRIVATE", "- Parent: hidden-reference");
    s.card("task/draft", "- Parent: private");
    s.put(
        "skills/common-edit/skill.md",
        "---\nname: other\ndescription: Hidden\n---",
    );
    s.shared(json!({"exclude":["PRIVAT?","skill.md"]}));
    let folded = s.root().join("TASK").exists();
    if !folded {
        s.guide("skills/common-edit", "Public");
        s.card("task/private", "");
    }
    let report = inspect(&s);
    if folded {
        assert_eq!(report.findings.len(), 1);
        assert!(matches!(
            report.findings[0].issue,
            CheckIssue::Reference(ReferenceIssue::Protected)
        ));
        assert!(!format!("{report:?}").contains("PRIVATE"));
    } else {
        assert!(report.ok() && report.findings.is_empty());
    }
}

#[test]
fn legacy_directories_are_ordinary_data_during_check_and_unregistration() {
    for slot in ["reference", "malformed", "link", "file"] {
        let s = Sandbox::new();
        s.shared(json!({"repositories":{"app":"toy/repo"}}));
        match slot {
            "reference" => s.card("templates/task/custom", "- Repos: app"),
            "malformed" => s.put("templates/task/custom/TASK.md", [0xff]),
            "link" => symlink("task", s.root().join("templates")).unwrap(),
            _ => s.put("templates", "ordinary file"),
        }
        expect(&s, &[]);
        let mut ws = s.open();
        let before = s.snapshot();
        ws.remove_repository("app").unwrap();
        let data = |files: Vec<(PathBuf, u32, Vec<u8>)>| {
            files
                .into_iter()
                .filter(|(p, _, _)| p.starts_with(s.root().join("templates")))
                .collect::<Vec<_>>()
        };
        assert_eq!(data(before), data(s.snapshot()));
    }
}

#[test]
fn link_checks_ignore_peer_local_settings_and_declared_actions() {
    let s = Sandbox::new();
    s.shared(json!({"links":{"desk":{"id":"other","path":"peer"}},"checks":{"ci":{"command":["not-a-program"],"description":"Offline only"}}}));
    s.put("peer/workspace-kit.json", CONFIG.replace("studio", "other"));
    s.put("peer/workspace-kit.local.json", "{");
    s.put("peer/task/private/TASK.md", "invalid");
    expect(&s, &[]);
    s.local(
        json!({"repositories":{"unknown":"copy"},"links":{"other":"another","desk":"missing"}}),
    );
    expect(
        &s,
        &[
            ("workspace.mapping", "workspace-kit.local.json"),
            ("workspace.mapping", "workspace-kit.local.json"),
            ("workspace.link", "desk"),
        ],
    );
    s.local(json!({}));
    s.put("peer/workspace-kit.json", CONFIG);
    assert!(matches!(
        inspect(&s).findings[0].issue,
        CheckIssue::Link(LinkState::Mismatch)
    ));
}

#[cfg(unix)]
#[test]
fn directory_type_checks_do_not_require_listing_local_or_delivery_folders() {
    let s = Sandbox::new();
    let folders = [
        "context",
        "local",
        "repos",
        "task/draft/local",
        "task/draft/output",
    ];
    for path in folders {
        s.put(&format!("{path}/untouched"), "Private contents");
    }
    let before = s.snapshot();
    for path in folders {
        fs::set_permissions(s.root().join(path), fs::Permissions::from_mode(0o000)).unwrap();
    }
    let report = s.open().check();
    for path in folders {
        let p = s.root().join(path);
        let prior = before.iter().find(|(name, _, _)| name == &p).unwrap().1;
        fs::set_permissions(p, fs::Permissions::from_mode(prior)).unwrap();
    }
    assert!(report.unwrap().findings.is_empty());
    assert_eq!(before, s.snapshot());
}

#[test]
fn visible_material_links_survive_code_comments_and_indentation() {
    let s = Sandbox::new();
    let lines = [
        "   [one](docs/one) `[example](docs/example)` [two](test/two)",
        " ``print(`item`)`` [三](output/三) [again](./docs/one#section)",
        "```` [example](docs/code) ```` [four](local/four)",
        "  [five](docs/five) <!-- [hidden](docs/hidden) --> [six](docs/six)",
        "<!-- [hidden](docs/hidden) --> [seven](test/seven) <!--",
        "``` [sample](docs/hidden)",
        "    --> [eight](output/eight) <!-- more --> [nine](local/nine)",
        "`<!--` [ten](docs/ten) <!-- ` --> [eleven](docs/eleven)",
        "    [indented](docs/no)",
        " \t[tab](docs/no)",
        "   > ` [quoted](docs/no) <!--",
        "  ~~~~md",
        "~~~",
        "[inside](docs/no) <!--",
        "   ~~~~~  ",
        "[twelve](test/twelve) `unterminated [example](docs/no)",
        "[thirteen](test/thirteen) <!-- [unfinished](docs/no)",
        "[still hidden](docs/no)",
    ];
    s.put(TASK, format!("{CARD}{}", lines.join("\r\n")));
    expect(
        &s,
        &[
            ("task.material", "task/draft/docs/one"),
            ("task.material", "task/draft/test/two"),
            ("task.material", "task/draft/output/三"),
            ("task.material", "task/draft/local/four"),
            ("task.material", "task/draft/docs/five"),
            ("task.material", "task/draft/docs/six"),
            ("task.material", "task/draft/test/seven"),
            ("task.material", "task/draft/output/eight"),
            ("task.material", "task/draft/local/nine"),
            ("task.material", "task/draft/docs/ten"),
            ("task.material", "task/draft/docs/eleven"),
            ("task.material", "task/draft/test/twelve"),
            ("task.material", "task/draft/test/thirteen"),
        ],
    );
}

#[test]
fn material_delimiters_are_literal_paired_and_confined_to_one_line() {
    let s = Sandbox::new();
    let lines = [
        "Text ](docs/alone) or [label] extra ](docs/unpaired)",
        r"\[escape](docs/escaped) [close\](docs/invalid) [x]\(docs/incomplete)",
        r"\\[label\]](docs/yes) \` [正文](./docs/笔记（初）.md#第二节)",
        "［样例］(docs/hidden) [样例]（docs/hidden） [未完成",
        "](docs/other-line) [label](docs/unfinished",
        "[path](docs/incomplete [ok](test/more)",
        "[a]<!-- hidden -->(docs/ambiguous) [b]`x`(docs/ambiguous)",
        "[x](docs/a(1).md) [y](docs/no(1) [outer](https://example.invalid/a(b))",
        "[a](docs/./x) [b](../docs/x) [c](docs//x) [d](test/) [e](output/a?q#x)",
        "[hidden](docs/a\\) [visible](local/visible)",
        "[`name`](docs/label) [`[skip](docs/fake)`](docs/real)",
        "```",
        "[hidden](docs/unfinished-fence)",
    ];
    s.put(TASK, format!("{CARD}{}", lines.join("\n")));
    expect(
        &s,
        &[
            ("task.material", "task/draft/docs/yes"),
            ("task.material", "task/draft/docs/笔记（初）.md"),
            ("task.material", "task/draft/test/more"),
            ("task.material", "task/draft/docs/a(1).md"),
            ("task.material", "task/draft/local/visible"),
            ("task.material", "task/draft/docs/label"),
            ("task.material", "task/draft/docs/real"),
        ],
    );
}

#[test]
fn long_material_lines_do_not_require_recursive_or_repeated_suffix_parsing() {
    let s = Sandbox::new();
    let many = 64 * 1024;
    let mut body = CARD.to_owned();
    body.push_str(&"[open](docs/unclosed".repeat(many));
    body.push_str("[完整](docs/完整[1].md)\n");
    body.push_str(&"[open](docs/unclosed ".repeat(many));
    body.push_str(&"``a`b`` <!--中--> ".repeat(many));
    body.push_str("[last](test/last)\n[x](docs/");
    body.push_str(&"(".repeat(many));
    body.push_str("\n[next](./docs/next#part)");
    s.put(TASK, body);
    expect(
        &s,
        &[
            ("task.material", "task/draft/docs/完整[1].md"),
            ("task.material", "task/draft/test/last"),
            ("task.material", "task/draft/docs/next"),
        ],
    );
}

#[test]
fn material_recovery_preserves_complete_links_and_only_retries_incomplete_targets() {
    let s = Sandbox::new();
    s.local(json!({"exclude":["private*"]}));
    let lines = [
        "[未完](docs/草，参考[定稿](docs/定稿.md)",
        "[Draft](docs/missing[Note](test/notes.md)[tail](output/deliverable)",
        "[a](local/a[b](docs/also-incomplete [skip](local/private-key)",
        "[a](local/a[b](docs/b) [skip](local/private-key)",
        "[a](docs/unclosed[b](docs/图[1](1).md)",
        "[a](docs/unclosed[b](https://example.invalid/[x](docs/hidden))",
        "[a](docs/unclosed[b](docs/private-folder/[label](docs/hidden))",
        "[p](docs/草稿[1].md)[q](docs/草稿(1).md)[r](docs/草稿[1](1).md)",
        "[x](https://example.invalid/[note](docs/hidden))",
        "[x](docs/private/[note](docs/hidden))",
        "[x](test/omitted[long label](local/source)<!--end-->[q](docs/草稿(1).md#again)",
        "[x](docs/oops[`label`](test/fixture)",
        "[x](docs/no[bad](docs/never[good](docs/final[1].md)",
        "[x](local/missing[run](test/final(1).md)`[hidden](docs/hidden)`",
    ];
    s.put(TASK, format!("{CARD}{}", lines.join("\n")));
    expect(
        &s,
        &[
            ("task.material", "task/draft/docs/定稿.md"),
            ("task.material", "task/draft/test/notes.md"),
            ("task.material", "task/draft/output/deliverable"),
            ("task.material", "task/draft/docs/b"),
            ("task.material", "task/draft/docs/图[1](1).md"),
            ("task.material", "task/draft/docs/草稿[1].md"),
            ("task.material", "task/draft/docs/草稿(1).md"),
            ("task.material", "task/draft/docs/草稿[1](1).md"),
            ("task.material", "task/draft/local/source"),
            ("task.material", "task/draft/test/fixture"),
            ("task.material", "task/draft/docs/final[1].md"),
            ("task.material", "task/draft/test/final(1).md"),
        ],
    );
}
