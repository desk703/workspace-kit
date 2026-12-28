//! Check the shipped text and JSON, including the examples an agent would copy.
use super::*;

const TYPES: [(&str, &str); 7] = [
    ("workspace", "AGENTS.md"),
    ("context", "context/voice.md"),
    ("domain", "domains/research/AGENTS.md"),
    ("skill", "skills/research-verify/SKILL.md"),
    ("tool", "tools/common-ratio/AGENTS.md"),
    ("task", "task/review/TASK.md"),
    ("repo", "task/review/TASK.md"),
];

fn spec(root: &Path, args: &[&str]) -> Value {
    let data: Value = serde_json::from_str(&run(root, args, true, 0)).unwrap();
    assert_eq!(data["schemaVersion"], 2);
    assert_eq!(data["version"], expected_version());
    for key in ["root", "workspace", "workspaceId"] {
        assert!(data.get(key).is_none());
    }
    data["result"].clone()
}

#[test]
fn offline_specifications_are_bilingual_and_only_load_on_request() {
    let f = Fixture::new();
    let root = &f.0;
    let before = untouched(root);
    let mut titles = std::collections::BTreeSet::new();
    let mut commands = BTreeMap::new();
    for (lang, sections) in [
        ("en", ["Checks", "Recommendations", "Example", "Verify"]),
        ("zh", ["检查规则", "建议", "示例", "验证"]),
    ] {
        let overview = run(root, &["--help", "--lang", lang], false, 0);
        for (id, _) in TYPES {
            assert!(overview.contains(&format!("wk {id}")));
            let args = [id, "--lang", lang];
            let page = spec(root, &args);
            let title = page["title"].as_str().unwrap();
            assert!(!title.is_empty() && titles.insert(title.to_owned()));
            let help = run(root, &[id, "--help", "--lang", lang], false, 0);
            assert!(help.contains(&format!("wk {id} [--lang")) && !help.contains("## "));
            let text = run(root, &args, false, 0);
            assert_eq!(page, json!({"id":id,"title":title,"body":text}));
            assert!(text.contains("wk check --json"));
            // The same commands must be usable in either translation.
            let mut examples: Vec<_> = text
                .split('`')
                .filter(|s| s.starts_with("wk ") || s.starts_with("--") || s.starts_with("awk "))
                .map(str::to_owned)
                .collect();
            examples.sort();
            if lang == "en" {
                commands.insert(id, examples);
            } else {
                assert_eq!(examples, commands[id], "{id}");
            }
            let mut rest = text.strip_prefix(&format!("# {title}\n")).unwrap();
            for section in sections {
                let (previous, next) = rest.split_once(&format!("\n## {section}\n")).unwrap();
                assert!(!previous.trim().is_empty());
                rest = next;
            }
            assert!(!rest.trim().is_empty());
        }
    }
    assert_eq!(before, untouched(root));
}

#[test]
fn specifications_ignore_workspace_state_and_reject_removed_commands() {
    let f = Fixture::new();
    let root = &f.0;
    let pages = TYPES.map(|(id, _)| spec(root, &[id]));
    put(root, "workspace-kit.json", "invalid");
    put(root, "tools/tool/AGENTS.md", "local override");
    let before = untouched(root);
    for ((id, _), expected) in TYPES.into_iter().zip(pages) {
        assert_eq!(spec(root, &[id, "--root", "missing"]), expected);
        assert_eq!(spec(root, &[id]), expected);
        run(root, &[id, "--git"], true, 2);
        run(root, &[id, "apply"], true, 2);
    }
    for lang in ["zh", "en"] {
        for args in [
            &["guide"][..],
            &["guide", "task"],
            &["guide", "--help"],
            &["task", "templates"],
            &["task", "templates", "--help"],
            &["task", "templates", "dev"],
            &["search"],
            &["local"],
        ] {
            let msg = run(root, &[&["--lang", lang], args].concat(), true, 2);
            assert!(msg.contains(if lang == "zh" {
                "不支持的命令"
            } else {
                "unsupported command"
            }));
        }
        for command in ["--help", "help"] {
            let text = run(root, &["--lang", lang, command], false, 0);
            assert!(!text.contains("wk guide") && !text.contains("templates"));
        }
    }
    assert_eq!(before, untouched(root));
}

#[test]
fn new_and_existing_workspaces_advertise_type_commands_without_loading_specs() {
    for lang in ["en", "zh"] {
        let f = Fixture::new();
        let root = &f.0;
        let init = query(root, &["workspace", "init", "--lang", lang]);
        assert!(contains(&init["result"]["commands"], "wk task"));
        assert!(contents(root, "AGENTS.md").contains("wk tool"));
        put(root, "AGENTS.md", "Legacy instructions");
        put(
            root,
            "tools/demo/AGENTS.md",
            "---\ndescription: Just an entry.\n---\n",
        );
        query(root, &["task", "new", "sample"]);
        let before = untouched(root);
        for dir in [".", "task/sample", "tools/demo", "context"] {
            let here = root.join(dir);
            let data = query(&here, &["--lang", lang]);
            assert!(contains(&data["result"]["commands"], "wk task"));
            let text = run(&here, &["--lang", lang], false, 0);
            assert!(text.contains("wk task") && text.contains("wk tool"));
            assert!(!text.contains("wk guide") && !text.contains("## "));
        }
        assert_eq!(report(root, 0), json!([]));
        assert_eq!(before, untouched(root));
    }
}

#[test]
fn every_embedded_example_passes_the_workspace_checks() {
    let f = Fixture::new();
    for (lang, example) in [("en", "team-en"), ("zh", "team")] {
        let root = f.copy(example);
        query(&root, &["task", "new", "review", "--lang", lang]);
        for (id, file) in TYPES {
            let page = spec(&root, &[id, "--lang", lang]);
            let text = page["body"].as_str().unwrap();
            let (intro, rest) = text.split_once("```markdown\n").unwrap();
            assert!(intro.contains(file));
            let (snippet, _) = rest.split_once("\n```").unwrap();
            assert!(!snippet.trim().is_empty());
            if id == "repo" {
                query(&root, &["repo", "add", "api", "example/api"]);
                let body = contents(&root, file).replacen("\n## ", &format!("\n{snippet}\n## "), 1);
                put(&root, file, body);
            } else {
                put(&root, file, snippet);
            }
        }
        assert_eq!(report(&root, 0), json!([]));
        let catalog = query(&root, &["find"]);
        assert_eq!(
            ids(&catalog),
            ["publishing", "research", "research-verify", "common-ratio"]
        );
        let card = query(&root, &["task", "show", "review", "--handoff"]);
        for key in ["goal", "authorization", "current"] {
            assert!(!card["result"][key].as_str().unwrap().is_empty());
        }
    }
}
