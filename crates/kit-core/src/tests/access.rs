//! Linux positive and negative controls on the actual open events.
use super::*;
use rustix::{
    fs::inotify::{self, CreateFlags, WatchFlags},
    io::{Errno, read},
};
use serde_json::json;

#[test]
fn no_protected_opens_across_discovery_validation_and_moves() {
    let s = Sandbox::new();
    s.shared(json!({"exclude":["tmp*","private"],"repositories":{"app":"team/app"}}));
    s.local(json!({"exclude":["restricted"],"repositories":{"app":"private/app"}}));
    let ws = Workspace::open(&s.root()).unwrap();
    let editor = ws.task_editor();
    let old = TaskId::new("old").unwrap();
    editor
        .create(&old, "general", Language::English, &Change::default())
        .unwrap();
    editor.archive(&old).unwrap();
    s.put(
        "templates/task/brief/TASK.md",
        "# Brief\n- Status: planned\n",
    );
    s.guide("skills/demo", "test");
    s.guide("tools/example", "test");
    let watch = inotify::init(CreateFlags::NONBLOCK | CreateFlags::CLOEXEC).unwrap();
    for name in [
        "task/tmp-x/TASK.md",
        "domains/restricted/AGENTS.md",
        "templates/task/private/TASK.md",
        "templates/task/brief/TASK.md",
        "templates/task/brief/restricted/input",
        "private/app/.git",
        "task/draft/private/notes",
        "archive/old/restricted/notes",
        "skills/tmp-test/SKILL.md",
        "tools/restricted/AGENTS.md",
        "local/session",
        "local/private/state",
        "skills/demo/scripts/helper",
        "tools/example/src/program",
    ] {
        s.put(name, "protected");
        let file = s.root().join(name);
        for path in [file.parent().unwrap(), &file] {
            inotify::add_watch(&watch, path, WatchFlags::OPEN).unwrap();
        }
    }
    ws.find(None, "").unwrap();
    ws.view().unwrap();
    s.open().view().unwrap();
    let inventory = ws.inventory(&Filter::default()).unwrap();
    assert!(inventory.protected && inventory.tasks.len() == 1);
    assert!(matches!(
        ws.read(&TaskId::new("tmp-x").unwrap()),
        Err(Error::Excluded)
    ));
    editor
        .create(
            &TaskId::new("another").unwrap(),
            "brief",
            Language::English,
            &Change::default(),
        )
        .unwrap();
    assert!(!ws.check_git().unwrap().ok());
    assert!(matches!(editor.archive(&id()), Err(Error::Excluded)));
    assert!(matches!(editor.restore(&old), Err(Error::Excluded)));
    ws.read(&id()).unwrap();
    ws.read_task(&old, TaskArea::Archive).unwrap();
    let mut bytes = [0; 4096];
    assert_eq!(read(&watch, &mut bytes), Err(Errno::AGAIN));
    inotify::add_watch(&watch, s.task(), WatchFlags::OPEN).unwrap();
    ws.read(&id()).unwrap();
    assert!(read(&watch, &mut bytes).unwrap() > 0);
}

#[test]
fn preview_opens_only_the_selected_guides_but_validation_is_explicit() {
    let s = Sandbox::new();
    s.guide("domains/research", "Research");
    for name in ["a", "b", "c", "d", "e", "f", "g"] {
        s.guide(&format!("skills/{name}"), "Brief")
    }
    let watch = inotify::init(CreateFlags::NONBLOCK | CreateFlags::CLOEXEC).unwrap();
    for name in [
        "domains/research/AGENTS.md",
        "skills/g/SKILL.md",
        "tools/research-log/AGENTS.md",
        "tools/research-log/src/main",
        "local/session",
        "skills/a/scripts/helper",
    ] {
        s.put(name, "outside of the preview");
        inotify::add_watch(&watch, s.root().join(name), WatchFlags::OPEN).unwrap();
    }
    let ws = s.open();
    let view = ws.view().unwrap();
    assert!(view.more && view.capabilities.len() == 6);
    let mut bytes = [0; 4096];
    assert_eq!(read(&watch, &mut bytes), Err(Errno::AGAIN));
    assert!(ws.check().unwrap().ok());
    assert!(read(&watch, &mut bytes).unwrap() > 0);
}
