//! Check the shipped text and JSON, including the examples an agent would copy.
use super::*;

const TOPICS: [(&str, &str); 7] = [
    ("workspace", "AGENTS.md"),
    ("context", "context/voice.md"),
    ("domain", "domains/research/AGENTS.md"),
    ("skill", "skills/research-verify/SKILL.md"),
    ("tool", "tools/common-ratio/AGENTS.md"),
    ("task", "task/review/TASK.md"),
    ("local", "local/review/notes.md"),
];

fn guide(root: &Path, args: &[&str]) -> Value {
    let data: Value = serde_json::from_str(&run(root, args, true, 0)).unwrap();
    assert_eq!(data["schemaVersion"], 2);
    assert_eq!(data["version"], expected_version());
    for key in ["root", "workspace", "workspaceId"] {
        assert!(data.get(key).is_none());
    }
    data["result"].clone()
}

#[test]
fn offline_topics_are_bilingual_and_only_load_on_request() {
    let f = Fixture::new();
    let root = &f.0;
    let before = untouched(root);
    let mut titles = std::collections::BTreeSet::new();
    let mut commands = BTreeMap::new();
    for (lang, sections) in [
        ("en", ["Checks", "Recommendations", "Example", "Verify"]),
        ("zh", ["检查规则", "建议", "示例", "验证"]),
    ] {
        let args = ["--lang", lang, "guide"];
        let index = guide(root, &args);
        let plain = run(root, &args, false, 0);
        assert!(index["overview"].as_str().unwrap().contains("wk check"));
        assert!(plain.contains(index["overview"].as_str().unwrap()));
        let topics = index["topics"].as_array().unwrap();
        assert_eq!(topics.len(), TOPICS.len());
        assert!(!plain.contains("## ") && !index.to_string().contains("## "));
        for (row, (id, _)) in topics.iter().zip(TOPICS) {
            let title = row["title"].as_str().unwrap();
            assert!(!title.is_empty() && titles.insert(title.to_owned()));
            assert_eq!(row, &json!({"id":id,"title":title}));
            assert!(
                plain
                    .lines()
                    .any(|s| s.starts_with(&format!("wk guide {id} ")) && s.ends_with(title))
            );
            let args = ["guide", id, "--lang", lang];
            let page = guide(root, &args);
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
fn guide_ignores_workspace_state_and_rejects_bad_topics_and_options() {
    let f = Fixture::new();
    let root = &f.0;
    let page = guide(root, &["guide", "tool"]);
    put(root, "workspace-kit.json", "invalid");
    put(root, "tools/tool/AGENTS.md", "local override");
    let before = untouched(root);
    assert_eq!(guide(root, &["guide", "tool", "--root", "missing"]), page);
    assert_eq!(guide(root, &["guide", "tool"]), page);
    for args in [
        &["guide", ""][..],
        &["guide", "../tool"],
        &["guide", "tool", "apply"],
        &["guide", "--git"],
        &["guide", "--apply"],
    ] {
        run(root, args, true, 2);
    }
    for (lang, error) in [("zh", "未知指引主题"), ("en", "unknown guide topic")] {
        let msg = run(root, &["guide", "other", "--lang", lang], true, 2);
        assert!(msg.contains(error) && msg.contains("wk guide"));
        let help = run(root, &["guide", "--help", "--lang", lang], false, 0);
        assert!(help.contains("wk guide [TOPIC]") && help.contains("wk guide tool"));
        assert!(run(root, &["--help", "--lang", lang], false, 0).contains("wk guide [TOPIC]"));
    }
    assert_eq!(before, untouched(root));
}

#[test]
fn new_and_existing_workspaces_point_to_guides_without_requiring_them() {
    for lang in ["en", "zh"] {
        let f = Fixture::new();
        let root = &f.0;
        let init = query(root, &["workspace", "init", "--lang", lang]);
        assert!(contains(&init["result"]["commands"], "wk guide"));
        assert!(contents(root, "AGENTS.md").contains("wk guide"));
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
            assert!(contains(&data["result"]["commands"], "wk guide"));
            let text = run(&here, &["--lang", lang], false, 0);
            assert!(text.contains("wk guide"));
            assert!(!text.contains("wk guide tool") && !text.contains("## "));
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
        for (id, file) in TOPICS {
            let page = guide(&root, &["guide", id, "--lang", lang]);
            let text = page["body"].as_str().unwrap();
            let (intro, rest) = text.split_once("```markdown\n").unwrap();
            assert!(intro.contains(file));
            let (snippet, _) = rest.split_once("\n```").unwrap();
            assert!(!snippet.trim().is_empty());
            put(&root, file, snippet);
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
