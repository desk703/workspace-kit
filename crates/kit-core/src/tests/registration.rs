use super::*;
use serde_json::{Value, json};

#[test]
fn editing_the_shared_marker_preserves_other_fields_and_invalidates_other_handles() {
    let s = Sandbox::new();
    s.init("other");
    fs::write(
        s.0.join("other/workspace-kit.json"),
        CONFIG.replace("studio", "team"),
    )
    .unwrap();
    s.shared(json!({"exclude":["private*"],"checks":{"run":{"description":"Example","command":["tool","a b"]}}}));
    s.local(json!({"exclude":["secret"]}));
    let local = fs::read(s.root().join("workspace-kit.local.json")).unwrap();
    let mut ws = s.open();
    let mut old = s.open();
    ws.link_workspace("other", Path::new("../other")).unwrap();
    ws.add_repository("app", "fiction/kit").unwrap();
    assert_eq!(ws.check_command("run").unwrap(), ["tool", "a b"]);
    assert_eq!(ws.checks().unwrap()["run"], "Example");
    assert_eq!(ws.registrations().unwrap()["app"], "fiction/kit");
    let marker = || {
        serde_json::from_slice::<Value>(&fs::read(s.root().join("workspace-kit.json")).unwrap())
            .unwrap()
    };
    assert_eq!(
        marker()["links"]["other"],
        json!({"id":"team","path":"../other"})
    );
    assert_eq!(marker()["exclude"], json!(["private*"]));
    let before = s.snapshot();
    assert!(matches!(old.registrations(), Err(Error::Conflict)));
    assert!(matches!(
        old.add_repository("other", "fiction/other"),
        Err(Error::Conflict)
    ));
    assert!(matches!(old.check_command("run"), Err(Error::Conflict)));
    assert!(ws.add_repository("bad", "invalid").is_err());
    assert!(ws.link_workspace("other", Path::new("../other")).is_err());
    assert_eq!(before, s.snapshot());
    ws.remove_repository("app").unwrap();
    ws.unlink_workspace("other").unwrap();
    for k in ["links", "repositories"] {
        assert!(marker().get(k).is_none());
    }
    assert_eq!(
        fs::read(s.root().join("workspace-kit.local.json")).unwrap(),
        local
    );
}

#[test]
fn removal_requires_complete_inventory_of_local_active_archived_and_template_references() {
    for slot in [
        "local",
        "task/draft",
        "archive/draft",
        "templates/task/custom",
        "broken",
        "excluded",
        "occupied",
    ] {
        let s = Sandbox::new();
        s.shared(json!({"repositories":{"app":"toy/repo"}}));
        match slot {
            "local" => s.local(json!({"repositories":{"app":"../app"}})),
            "broken" => s.put("archive/lost/TASK.md", "unparseable"),
            "excluded" => {
                s.local(json!({"exclude":["secret"]}));
                s.put("archive/secret/TASK.md", "hidden");
            }
            "occupied" => s.put(".wk-config.tmp", "another writer"),
            _ => s.card(slot, "- Repos: app"),
        }
        let mut ws = s.open();
        let before = s.snapshot();
        assert!(ws.remove_repository("app").is_err(), "{slot}");
        assert_eq!(before, s.snapshot(), "{slot}");
    }
}

#[test]
fn independent_handles_cannot_lose_another_registration() {
    let s = Sandbox::new();
    let barrier = Barrier::new(2);
    let mut writers = [s.open(), s.open()];
    std::thread::scope(|scope| {
        let jobs: Vec<_> = writers
            .iter_mut()
            .zip(["first", "second"])
            .map(|(ws, key)| {
                let ready = &barrier;
                scope.spawn(move || {
                    ready.wait();
                    ws.add_repository(key, &format!("team/{key}"))
                })
            })
            .collect();
        assert_eq!(
            jobs.into_iter()
                .map(|j| j.join().unwrap())
                .filter(Result::is_ok)
                .count(),
            1
        );
    });
    assert_eq!(s.open().registrations().unwrap().len(), 1);
    assert!(!s.root().join(".wk-config.tmp").exists());
}
