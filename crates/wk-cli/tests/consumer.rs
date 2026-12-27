//! An external caller, also compiled independently with edition 2021. No private crates or CLI internals.
mod support;
use kit_core::{Change, Error, Revision, Status, TaskArea, TaskId, TemplateLanguage, Workspace};
use serde_json::{Value, json};
use std::{fs, path::Path, process::Command};
use support::{candidate, expected_version};

fn wk(root: &Path, args: &[&str], exit: i32) -> Value {
    let output = Command::new(candidate())
        .env_clear()
        .env("PATH", "")
        .env("WK_LANG", "en")
        .current_dir(root.parent().unwrap())
        .args(["--root"])
        .arg(root)
        .arg("--json")
        .args(args)
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(exit), "{output:?}");
    if exit != 0 && output.stdout.is_empty() {
        assert!(!output.stderr.is_empty());
        return Value::Null;
    }
    assert!(output.stderr.is_empty());
    let data: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(data["schemaVersion"], 2);
    assert_eq!(data["version"], expected_version());
    assert_eq!(data["workspaceId"], "same");
    assert_eq!(data["root"], json!(root));
    data["result"].clone()
}

fn init(path: &Path) -> Workspace {
    fs::create_dir(path).unwrap();
    let mut ws = Workspace::init(
        path,
        Some("same"),
        Some("Studio"),
        TemplateLanguage::English,
    )
    .unwrap();
    ws.add_repository("app", "example/app").unwrap();
    ws
}

fn compare(ws: &Workspace, id: &TaskId, area: TaskArea) -> Revision {
    let detail = ws.read_task(id, area).unwrap();
    let mut args = vec!["task", "show", id.as_str()];
    if area == TaskArea::Archive {
        args.push("--archived")
    }
    let result = wk(ws.root(), &args, 0);
    assert_eq!(detail.task.id, *id);
    assert_eq!(result["task"], json!(detail.task));
    assert_eq!(result["revision"], detail.revision.as_str());
    assert_eq!(result["body"], json!(detail.body));
    assert_eq!(
        result["body"].as_str().unwrap().as_bytes(),
        fs::read(ws.root().join(detail.task.path)).unwrap()
    );
    detail.revision
}

#[test]
fn same_ids_and_revisions_stay_bound_to_the_selected_physical_copy() {
    let temp = tempfile::tempdir().unwrap();
    let dir = temp.path().canonicalize().unwrap();
    let a = init(&dir.join("a"));
    let b = init(&dir.join("b"));
    assert_eq!(a.id(), b.id());
    assert_ne!(a.root(), b.root());
    let id = TaskId::new("draft").unwrap();
    let task = a
        .task_editor()
        .create(
            &id,
            "general",
            TemplateLanguage::English,
            &Change {
                repositories: Some("app".into()),
                ..Change::default()
            },
        )
        .unwrap();
    assert_eq!(
        wk(b.root(), &["task", "new", "draft", "--repos=app"], 0),
        json!(task)
    );
    let before = compare(&a, &id, TaskArea::Active);
    assert_eq!(compare(&b, &id, TaskArea::Active), before);
    let file = |root: &Path| root.join("task/draft/TASK.md");
    let old = fs::read(file(b.root())).unwrap();
    let change = Change {
        owner: Some("Rae".into()),
        status: Some(Status::Review),
        ..Change::default()
    };
    let mut args = vec![
        "task",
        "update",
        "draft",
        "--owner=Rae",
        "--status=review",
        "--if-match",
        before.as_str(),
        "--dry-run",
    ];
    let preview = a.preview(&id, &change, Some(&before)).unwrap();
    let cli = wk(a.root(), &args, 0);
    assert_eq!(cli["revision"], before.as_str());
    assert_eq!(cli["task"], json!(preview.task));
    assert_eq!(cli["body"], json!(preview.body));
    assert_eq!(fs::read(file(a.root())).unwrap(), old);
    args.pop();
    let saved = a.update(&id, &change, Some(&before)).unwrap();
    assert_eq!(saved.task.owner, "Rae");
    assert_eq!(saved.task.status, Status::Review);
    assert!(saved.body.is_none());
    assert_ne!(saved.revision, before);
    assert_eq!(wk(a.root(), &args, 1), Value::Null);
    assert!(matches!(
        a.update(&id, &change, Some(&before)),
        Err(Error::Conflict)
    ));
    assert_eq!(compare(&a, &id, TaskArea::Active), saved.revision);
    assert_eq!(fs::read(file(b.root())).unwrap(), old);
    let committed = wk(b.root(), &args, 0);
    assert_eq!(committed["revision"], saved.revision.as_str());
    assert_eq!(committed["task"], json!(saved.task));
    assert!(committed.get("body").is_none());
    assert_eq!(compare(&b, &id, TaskArea::Active), saved.revision);
    let archived = a.task_editor().archive(&id).unwrap();
    assert!(archived.archived);
    assert_eq!(
        wk(b.root(), &["task", "archive", "draft"], 0),
        json!(archived)
    );
    assert!(a.update(&id, &change, None).is_err());
    for ws in [&a, &b] {
        assert_eq!(compare(ws, &id, TaskArea::Archive), saved.revision);
    }
    let restored = b.task_editor().restore(&id).unwrap();
    assert_eq!(
        wk(a.root(), &["task", "restore", "draft"], 0),
        json!(restored)
    );
    for ws in [&a, &b] {
        assert_eq!(compare(ws, &id, TaskArea::Active), saved.revision);
        let report = ws.check().unwrap();
        assert!(report.ok() && report.findings.is_empty());
        assert_eq!(
            wk(ws.root(), &["check"], 0),
            json!({"ok":true,"findings":[]})
        );
    }
    fs::remove_file(a.root().join("AGENTS.md")).unwrap();
    let report = a.check().unwrap();
    let json = wk(a.root(), &["check"], 1);
    assert!(!report.ok());
    assert_eq!(json["ok"], false);
    assert_eq!(report.findings.len(), 1);
    assert_eq!(json["findings"][0]["path"], "AGENTS.md");
    assert_eq!(json["findings"][0]["code"], report.findings[0].issue.code());
    let third = dir.join("previous");
    fs::rename(a.root(), &third).unwrap();
    fs::rename(b.root(), a.root()).unwrap();
    let intact = fs::read(file(a.root())).unwrap();
    assert!(matches!(a.read(&id), Err(Error::Conflict)));
    assert!(matches!(
        a.preview(&id, &change, Some(&saved.revision)),
        Err(Error::Conflict)
    ));
    assert!(matches!(
        a.update(&id, &change, Some(&saved.revision)),
        Err(Error::Conflict)
    ));
    assert!(matches!(a.check(), Err(Error::Conflict)));
    assert!(matches!(b.read(&id), Err(Error::Conflict)));
    assert_eq!(fs::read(file(a.root())).unwrap(), intact);
    assert_eq!(
        compare(&Workspace::open(a.root()).unwrap(), &id, TaskArea::Active),
        saved.revision
    );
}
