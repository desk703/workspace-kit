//! Exercise the public query API on disposable, independently mutable directories.
use super::*;
use serde_json::{Value, json};

impl Sandbox {
    pub(super) fn put(&self, path: &str, data: impl AsRef<[u8]>) {
        let path = self.root().join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, data).unwrap();
    }

    pub(super) fn shared(&self, extra: Value) {
        let mut settings: Value = serde_json::from_str(CONFIG).unwrap();
        settings
            .as_object_mut()
            .unwrap()
            .extend(extra.as_object().unwrap().clone());
        self.put("workspace-kit.json", settings.to_string());
    }

    pub(super) fn local(&self, settings: Value) {
        self.put("workspace-kit.local.json", settings.to_string());
    }

    pub(super) fn card(&self, path: &str, extra: &str) {
        self.put(
            &format!("{path}/TASK.md"),
            CARD.replace("## Goal", &format!("{extra}\n## Goal")),
        );
        self.put(&format!("{path}/AGENTS.md"), "Read TASK.md");
    }

    pub(super) fn guide(&self, path: &str, text: &str) {
        let guide = if path.starts_with("skills/") {
            "SKILL.md"
        } else {
            "AGENTS.md"
        };
        let name = if guide == "SKILL.md" {
            format!("name: {}\n", path.rsplit('/').next().unwrap())
        } else {
            String::new()
        };
        self.put(
            &format!("{path}/{guide}"),
            format!("---\n{name}description: {text}\n---\nOnly in body."),
        );
    }

    fn stale(&self, ws: &Workspace) {
        let before = self.snapshot();
        assert!(matches!(ws.view(), Err(Error::Conflict)));
        assert!(matches!(ws.current_task(), Err(Error::Conflict)));
        assert!(ws.read(&id()).is_err());
        assert!(ws.read_task(&id(), TaskArea::Archive).is_err());
        assert!(ws.inventory(&Filter::default()).is_err());
        assert!(ws.find(None, "").is_err());
        assert!(ws.linked().is_err());
        assert!(ws.preview(&id(), &owner("No"), None).is_err());
        assert!(ws.update(&id(), &owner("No"), None).is_err());
        assert_eq!(before, self.snapshot());
    }
}

#[test]
fn nearer_markers_at_any_level_invalidate_discovery_but_not_an_explicit_root() {
    let s = Sandbox::new();
    let root = Workspace::open(&s.root()).unwrap();
    let ws = s.open();
    let start = s.root().join("task/draft/docs");
    for level in ["task", "task/draft", "task/draft/docs"] {
        let dir = s.root().join(level);
        let git = dir.join(".git");
        fs::create_dir(&git).unwrap();
        s.stale(&ws);
        assert!(matches!(Workspace::discover(&start), Err(Error::Outside)));
        fs::remove_dir(&git).unwrap();
        fs::write(&git, "gitdir: somewhere").unwrap();
        s.stale(&ws);
        let marker = dir.join("workspace-kit.json");
        fs::write(&marker, CONFIG.replace("studio", "inner")).unwrap();
        s.stale(&ws);
        assert_eq!(Workspace::discover(&start).unwrap().id().as_str(), "inner");
        assert_eq!(root.view().unwrap().scope, "workspace");
        assert!(matches!(root.current_task(), Err(Error::NoTask)));
        fs::remove_file(git).unwrap();
        fs::write(&marker, "{").unwrap();
        s.stale(&ws);
        assert!(Workspace::discover(&start).is_err());
        fs::remove_file(&marker).unwrap();
        symlink("absent", &marker).unwrap();
        s.stale(&ws);
        fs::remove_file(&marker).unwrap();
        assert_eq!(ws.current_task().unwrap(), id());
    }
}

#[test]
fn discovery_pins_each_ancestor_even_if_the_leaf_is_preserved() {
    let s = Sandbox::new();
    let ws = s.open();
    let start = s.root().join("task/draft/docs");
    let saved = s.0.join("saved");
    fs::rename(&start, &saved).unwrap();
    s.stale(&ws);
    fs::create_dir(&start).unwrap();
    s.stale(&ws);
    fs::remove_dir(&start).unwrap();
    symlink(&saved, &start).unwrap();
    s.stale(&ws);
    #[cfg(unix)]
    fs::remove_file(&start).unwrap();
    #[cfg(windows)]
    fs::remove_dir(&start).unwrap();
    fs::rename(&saved, &start).unwrap();
    assert!(ws.view().is_ok());
    fs::rename(s.root().join("task"), &saved).unwrap();
    fs::create_dir(s.root().join("task")).unwrap();
    fs::rename(saved.join("draft"), s.root().join("task/draft")).unwrap();
    assert_eq!(s.open().current_task().unwrap(), id());
    s.stale(&ws);
}

#[test]
fn lifetime_checks_cover_all_queries_and_changed_shared_and_local_settings() {
    let s = Sandbox::new();
    let ws = s.open();
    s.shared(json!({"name": "New name"}));
    s.stale(&ws);
    s.shared(json!({"repositories": {}}));
    s.stale(&ws);
    s.shared(json!({}));
    let unchanged = s.open();
    s.local(json!({"links":{}}));
    s.stale(&unchanged);
    let mapped = s.open();
    s.local(json!({"repositories":{}}));
    s.stale(&mapped);
    s.local(json!({"exclude":["docs"]}));
    s.stale(&ws);
    assert!(matches!(
        Workspace::discover(&s.root().join("task/draft/docs")),
        Err(Error::Excluded)
    ));
    s.local(json!({"links":{"peer":"../other"}}));
    let mapped = s.open();
    s.local(json!({"links":{"peer":"../renamed"}}));
    s.stale(&mapped);
    s.put("workspace-kit.local.json", "{");
    assert!(ws.inventory(&Filter::default()).is_err());
    assert!(ws.linked().is_err());
    assert!(ws.find(None, "").is_err());
}

#[test]
fn extension_fields_use_the_full_editor_and_still_enforce_exclusions() {
    let s = Sandbox::new();
    for (shared, local) in [
        (json!({"repositories": {}}), json!({})),
        (json!({"links": {}}), json!({})),
        (json!({"checks": {}}), json!({})),
        (
            json!({"checks":{"off":{"command":["unused"],"description":"Never run"}}}),
            json!({}),
        ),
        (json!({}), json!({"repositories":{}})),
        (json!({}), json!({"links":{}})),
        (json!({"exclude":["never[0-9]"]}), json!({})),
        (json!({}), json!({"exclude":["x[^a-z]"]})),
    ] {
        s.shared(shared);
        s.local(local);
        s.put(TASK, CARD);
        let before = s.snapshot();
        let ws = s.open();
        assert_eq!(ws.inventory(&Filter::default()).unwrap().valid_count, 1);
        let rev = ws.read(&id()).unwrap().revision;
        let preview = ws.preview(&id(), &owner("Sam"), Some(&rev)).unwrap();
        let direct = ws
            .task_editor()
            .preview(&id(), &owner("Sam"), Some(&rev))
            .unwrap();
        assert_eq!(preview.body, direct.body);
        assert_eq!(preview.revision, rev);
        assert_eq!(before, s.snapshot());
        let saved = ws.update(&id(), &owner("Sam"), Some(&rev)).unwrap();
        assert_ne!(saved.revision, rev);
        assert_eq!(ws.read(&id()).unwrap().body, preview.body);
        let after = s.snapshot();
        assert!(matches!(
            ws.update(&id(), &owner("No"), Some(&rev)),
            Err(Error::Conflict)
        ));
        assert_eq!(after, s.snapshot());
    }
    for pattern in ["T[AB]SK.md", "dra[f]t", "tas[k]"] {
        s.local(json!({"exclude":[pattern]}));
        let ws = Workspace::open(&s.root()).unwrap();
        let before = s.snapshot();
        assert!(ws.preview(&id(), &owner("No"), None).is_err());
        assert!(ws.update(&id(), &owner("No"), None).is_err());
        assert_eq!(before, s.snapshot());
    }
}

#[test]
fn active_and_archived_filters_share_validation_and_keep_prefilter_counts() {
    let s = Sandbox::new();
    s.guide("domains/editorial", "Editorial");
    s.guide("domains/order", "Orders");
    s.card("archive/old", "");
    s.card(
        "task/report",
        "- Parent: old\n- Domain: editorial\n- Related: order",
    );
    s.card("task/child", "- Parent: report");
    s.card("task/orphan", "- Parent: missing");
    s.card("task/loop", "- Parent: loop");
    s.card("task/twin", "");
    s.card("archive/twin", "");
    s.card("task/ref", "- Domain: private");
    s.card("task/copy", "- Repos: unregistered");
    s.card("task/hidden0", "");
    s.card("task/.hidden", "");
    s.shared(json!({"exclude":["hid*[0-3]"]}));
    s.local(json!({"exclude":["priv?te"]}));
    let before = s.snapshot();
    let ws = s.open();
    let mut filter = Filter {
        area: TaskArea::Active,
        parent: Some("old".into()),
        kind: Some("article".into()),
        query: Some("PoRT drA".into()),
        status: Some(Status::Review),
        domain: Some("order".into()),
    };
    let list = ws.inventory(&filter).unwrap();
    assert_eq!((list.valid_count, list.invalid_count()), (3, 4));
    assert!(list.protected && list.incomplete());
    assert_eq!(list.tasks.len(), 1);
    assert_eq!(list.tasks[0].id.as_str(), "report");
    filter.status = Some(Status::Blocked);
    let none = ws.inventory(&filter).unwrap();
    assert_eq!((none.valid_count, none.invalid_count()), (3, 4));
    assert!(none.tasks.is_empty());
    let archived = ws
        .inventory(&Filter {
            area: TaskArea::Archive,
            ..Filter::default()
        })
        .unwrap();
    assert_eq!((archived.valid_count, archived.invalid_count()), (1, 1));
    assert!(archived.tasks[0].archived);
    let old = TaskId::new("old").unwrap();
    assert!(ws.read(&old).is_err());
    assert_eq!(
        ws.read_task(&old, TaskArea::Archive).unwrap().task.path,
        "archive/old/TASK.md"
    );
    assert_eq!(before, s.snapshot());
    // A later inventory must not reuse cached parents from the previous call.
    s.card("archive/old", "- Parent: child");
    let list = ws.inventory(&Filter::default()).unwrap();
    assert_eq!((list.valid_count, list.invalid_count()), (1, 6));
}

#[test]
fn excluded_references_stop_parent_fallback_without_disclosing_names() {
    let s = Sandbox::new();
    s.card("task/dependent", "- Parent: sensitive");
    s.card("archive/sensitive", "");
    s.local(json!({"exclude":["sens*"]}));
    let ws = s.open();
    let list = ws.inventory(&Filter::default()).unwrap();
    assert_eq!((list.valid_count, list.invalid_count()), (1, 0));
    assert!(list.protected && !format!("{list:?}").contains("sensitive"));
    s.local(json!({"exclude":["archive"]}));
    let list = s.open().inventory(&Filter::default()).unwrap();
    assert!(list.protected && list.invalid_count() == 0);
    s.local(json!({"exclude":["task"]}));
    let root = Workspace::open(&s.root()).unwrap();
    let list = root.inventory(&Filter::default()).unwrap();
    assert!(list.protected && list.valid_count == 0 && list.invalid_count() == 0);
    assert!(matches!(root.read(&id()), Err(Error::Excluded)));
}

#[test]
fn both_card_and_guide_must_be_real_files_and_have_independent_limits() {
    let s = Sandbox::new();
    let ws = s.open();
    let guide = s.root().join("task/draft/AGENTS.md");
    fs::remove_file(&guide).unwrap();
    symlink(s.task(), &guide).unwrap();
    let issue = ws.inventory(&Filter::default()).unwrap().issues.remove(0);
    assert!(matches!(issue, Issue::Access { path, .. } if path.ends_with("AGENTS.md")));
    fs::remove_file(&guide).unwrap();
    fs::write(&guide, "guide").unwrap();
    fs::OpenOptions::new()
        .write(true)
        .open(s.task())
        .unwrap()
        .set_len((16 << 20) + 1)
        .unwrap();
    assert!(
        matches!(ws.read(&id()), Err(Error::At { path, source }) if path == TASK && matches!(*source, Error::TooLarge))
    );
    s.put(TASK, format!("{CARD_PREFIX}{}", "#".repeat(64 << 10)));
    assert!(ws.read(&id()).unwrap_err().to_string().contains("64 KiB"));
    s.put(TASK, format!("{CARD}{}", "#".repeat(64 << 10)));
    assert!(ws.read(&id()).is_ok());
    fs::remove_file(s.task()).unwrap();
    symlink(&guide, s.task()).unwrap();
    assert_eq!(ws.inventory(&Filter::default()).unwrap().invalid_count(), 1);
}

const CARD_PREFIX: &str = "# Draft\n- Kind: article\n- Status: review\n";

#[test]
fn links_probe_only_the_direct_shared_marker_and_never_fall_back() {
    let s = Sandbox::new();
    s.shared(json!({"links":{
        "peer":{"id":"desk","path":"../desk"},
        "absent":{"id":"ghost","path":"../missing"}
    }}));
    let peer = s.0.join("desk");
    fs::create_dir(&peer).unwrap();
    fs::write(peer.join("workspace-kit.local.json"), "malformed").unwrap();
    let marker = peer.join("workspace-kit.json");
    fs::write(&marker, CONFIG.replace("studio", "desk")).unwrap();
    let ws = s.open();
    let rows = ws.linked().unwrap();
    assert_eq!(rows[0].name, "absent");
    assert_eq!(rows[0].state, LinkState::Unavailable);
    assert!(!rows[0].located && rows[0].path == Some(s.0.join("missing")));
    assert_eq!(rows[1].state, LinkState::Verified);
    assert!(rows[1].located && !rows[1].mapped);
    fs::write(&marker, CONFIG).unwrap();
    assert_eq!(ws.linked().unwrap()[1].state, LinkState::Mismatch);
    fs::write(&marker, "{}").unwrap();
    assert!(ws.linked().unwrap()[1].path.is_none());
    fs::write(&marker, CONFIG.replace("studio", "desk")).unwrap();
    symlink(&peer, s.0.join("alias")).unwrap();
    for target in ["../alias", "../alias/deeper", "../secret/peer"] {
        s.local(json!({"links":{"peer":target}, "exclude":["secret"]}));
        let rows = s.open().linked().unwrap();
        assert!(rows[1].mapped && !rows[1].located && rows[1].path.is_none());
    }
    s.local(json!({"links":{"peer":peer}, "exclude":["de[k-s]k"]}));
    let row = s.open().linked().unwrap().remove(1);
    assert!(row.declared.is_empty() && row.path.is_none() && !row.located);
    s.local(json!({"links":{"peer":peer}}));
    assert_eq!(s.open().linked().unwrap()[1].state, LinkState::Verified);
}

#[test]
fn checkout_resolution_distinguishes_required_copies_links_and_protected_layouts() {
    use RepositoryWarning as W;
    let s = Sandbox::new();
    s.shared(json!({"repositories":{"api":"example/api"}}));
    s.local(json!({"repositories":{"api":"../checkout"}}));
    s.put("repos/api/.git", "gitdir: ignored");
    s.card("task/draft", "- Repos: api\n- Task Copies: api");
    let get = || s.open().view().unwrap().repositories.remove(0);
    let copy = get();
    assert!(copy.task_copy && !copy.mapped && copy.path.is_none());
    assert_eq!(copy.warning, Some(W::MissingCopy));
    let path = s.root().join("task/draft/repos/api");
    fs::create_dir_all(&path).unwrap();
    assert_eq!(get().warning, Some(W::MissingGit));
    symlink("missing", path.join(".git")).unwrap();
    assert_eq!(get().warning, Some(W::Symlink));
    fs::remove_file(path.join(".git")).unwrap();
    s.put("task/draft/repos/api/.git", "gitdir: ignored");
    assert_eq!(get().path, Some(path.clone()));
    s.local(json!({"exclude":["a?i"]}));
    let protected = get();
    assert_eq!(protected.warning, Some(W::Excluded));
    assert!(protected.declared.is_empty() && protected.path.is_none());
    s.local(json!({}));
    s.card("task/draft", "- Repos: api");
    assert!(matches!(get().warning, Some(W::UnexpectedEntry(_))));
    fs::remove_dir_all(path).unwrap();
    for target in [".", "task/other", "archive/old", "repos/../task"] {
        s.local(json!({"repositories":{"api":target}}));
        assert_eq!(get().warning, Some(W::InvalidMapping));
    }
    s.local(json!({"repositories":{"api":"../checkout"}}));
    let mapped = get();
    assert!(mapped.mapped && !mapped.task_copy);
    assert_eq!(mapped.path, Some(s.0.join("checkout")));
    symlink(s.root().join("repos/api"), s.0.join("checkout")).unwrap();
    assert_eq!(get().warning, Some(W::Symlink));
    fs::create_dir(s.root().join("task/draft/repo")).unwrap();
    assert_eq!(get().warning, Some(W::Ambiguous));
    s.local(json!({"exclude":["repo"]}));
    assert_eq!(get().warning, Some(W::Excluded));
}

#[test]
fn missing_entries_outside_the_current_scope_only_affect_explicit_discovery() {
    let s = Sandbox::new();
    s.guide("domains/publishing", "Publishing");
    s.put("skills/publishing-proof/notes", "no entry");
    let ws = s.open();
    let view = ws.view().unwrap();
    assert!(view.capabilities.is_empty());
    assert!(!view.warnings.contains(&Warning::SkippedCapabilities));
    let search = ws.find(Some(CapabilityKind::Skill), "").unwrap();
    assert!(search.items.is_empty());
    assert!(
        matches!(&search.issues[..], [Issue::Access { path, .. }] if path == "skills/publishing-proof/SKILL.md")
    );
    assert!(!ws.check().unwrap().ok());
}

#[test]
fn search_uses_the_longest_domain_and_reports_broken_entries_even_without_hits() {
    let s = Sandbox::new();
    for path in [
        "domains/order",
        "domains/order-tax",
        "skills/order-tax-total",
        "tools/order-cost",
        "skills/common-plan",
        "tools/plain",
    ] {
        s.guide(path, "Find the tax rate");
    }
    s.guide("tools/unknown-rate", "Invalid");
    s.guide("skills/order-private", "Excluded");
    s.guide("tools/common-", "Invalid");
    s.guide("tools/.hidden", "Hidden");
    s.put("tools/missing/file", "no guide");
    symlink(s.root().join("tools/plain"), s.root().join("tools/linked")).unwrap();
    s.shared(json!({"exclude":["*-priv[ab]te"]}));
    let ws = s.open();
    let search = ws.find(None, "RaTe").unwrap();
    assert_eq!(search.issues.len(), 4);
    assert_eq!(search.items.len(), 6);
    assert_eq!(search.items[3].id, "order-tax-total");
    assert_eq!(search.items[3].domain, "order-tax");
    assert_eq!(search.items[2].domain, "");
    assert_eq!(search.items[5].domain, "");
    let skills = ws.find(Some(CapabilityKind::Skill), "TOTAL").unwrap();
    assert_eq!(skills.items.len(), 1);
    assert!(skills.issues.is_empty());
    let none = ws.find(None, "Only in body").unwrap();
    assert!(none.items.is_empty() && none.issues.len() == 4);
    let domains = ws.find(Some(CapabilityKind::Domain), "").unwrap();
    assert!(domains.issues.is_empty() && domains.items.len() == 2);
    fs::remove_file(s.root().join("domains/order-tax/AGENTS.md")).unwrap();
    let skills = ws.find(Some(CapabilityKind::Skill), "total").unwrap();
    assert_eq!(skills.items[0].domain, "order-tax");
    assert!(skills.issues.is_empty());
}

#[test]
fn first_screen_interleaves_kinds_within_each_scope_and_limits_domain_entries() {
    let s = Sandbox::new();
    for path in [
        "domains/alpha",
        "domains/beta",
        "skills/alpha-a",
        "skills/alpha-b",
        "skills/beta-a",
        "tools/alpha-z",
        "tools/beta-z",
        "tools/common-a",
    ] {
        s.guide(path, "About");
    }
    s.card("task/draft", "- Domain: beta\n- Related: alpha");
    let ids = |ws: Workspace| {
        let view = ws.view().unwrap();
        assert!(view.more);
        view.capabilities
            .into_iter()
            .map(|c| c.id)
            .collect::<Vec<_>>()
    };
    let root = Workspace::open(&s.root()).unwrap();
    assert_eq!(
        ids(root),
        ["alpha", "alpha-a", "alpha-z", "beta", "alpha-b", "beta-z"]
    );
    assert_eq!(
        ids(s.open()),
        ["beta", "beta-a", "beta-z", "alpha", "alpha-a", "alpha-z"]
    );
    let scoped = Workspace::discover(&s.root().join("domains/beta")).unwrap();
    let view = scoped.view().unwrap();
    assert!(!view.more);
    assert_eq!(
        view.capabilities
            .iter()
            .map(|c| c.id.as_str())
            .collect::<Vec<_>>(),
        ["beta", "beta-a", "beta-z", "common-a"]
    );
    assert_eq!(scoped.find(None, "alpha").unwrap().items.len(), 4);
    for i in 0..11 {
        s.guide(&format!("domains/group{i}"), "More");
    }
    let view = Workspace::open(&s.root()).unwrap().view().unwrap();
    assert_eq!(
        view.entries
            .iter()
            .filter(|path| path.starts_with("domains/"))
            .count(),
        13
    );
    assert_eq!(view.entries.last().unwrap(), "domains/");
}

#[test]
fn description_reads_stop_after_4096_bytes_and_clip_by_character() {
    let s = Sandbox::new();
    let ws = s.open();
    let description = || {
        ws.find(Some(CapabilityKind::Tool), "")
            .unwrap()
            .items
            .remove(0)
            .description
    };
    s.guide("tools/plan", &"稿".repeat(121));
    assert_eq!(description(), format!("{}…", "稿".repeat(119)));
    s.put(
        "tools/plan/AGENTS.md",
        "---\r\ndescription: ' 待核对 '\r\n---\r\n",
    );
    assert_eq!(description(), "待核对");
    for text in [
        "one\ndescription: two",
        "|",
        ">",
        "# note",
        "[bad]",
        "{bad}",
        "'half",
        "a\tb",
    ] {
        s.guide("tools/plan", text);
        assert_eq!(description(), "");
    }
    s.put("tools/plan/AGENTS.md", b"---\ndescription: \xff\n---\n");
    assert_eq!(description(), "");
    let prefix = "---\ndescription: good\n";
    for extra in [0, 1] {
        let pad = "x".repeat(4096 + extra - prefix.len() - 4);
        s.put("tools/plan/AGENTS.md", format!("{prefix}{pad}\n---\n"));
        assert_eq!(description(), if extra == 0 { "good" } else { "" });
    }
}

#[test]
fn actual_names_are_rechecked_on_pinned_handles_and_protected_cards_stay_private() {
    for (slot, alias, pattern) in [
        ("task", "TASK", "TA?K"),
        ("task/draft", "task/DRAFT", "DRAF*"),
        (TASK, "task/draft/task.md", "task.m?"),
    ] {
        let s = Sandbox::new();
        s.local(json!({"exclude":[pattern]}));
        let ws = s.open();
        let roots = Workspace::open(&s.root()).unwrap();
        let old = ws.read(&id()).unwrap().revision;
        let path = s.root().join(slot);
        fs::rename(&path, s.root().join(alias)).unwrap();
        if !path.exists() {
            // On a case-sensitive volume, an unrelated protected name must
            // not affect the distinct replacement task or its revision.
            s.card("task/draft", "");
            s.put(TASK, CARD);
            let copy = s.root().join(alias);
            let protected = if copy.is_dir() {
                copy.join(if slot == "task" {
                    "draft/TASK.md"
                } else {
                    "TASK.md"
                })
            } else {
                copy
            };
            let prior = fs::read(&protected).unwrap();
            roots.update(&id(), &owner("Ada"), Some(&old)).unwrap();
            assert_eq!(fs::read(&protected).unwrap(), prior);
            continue;
        }
        let before = s.snapshot();
        if slot != TASK {
            assert!(matches!(ws.current_task(), Err(Error::Conflict)));
            assert!(Workspace::discover(&s.root().join("task/draft/docs")).is_err());
        }
        assert!(ws.view().is_err());
        assert!(matches!(roots.read(&id()), Err(Error::Excluded)));
        assert!(matches!(
            roots.preview(&id(), &owner("Ada"), Some(&old)),
            Err(Error::Excluded)
        ));
        assert!(matches!(
            roots.update(&id(), &owner("Ada"), Some(&old)),
            Err(Error::Excluded)
        ));
        let list = roots.inventory(&Filter::default()).unwrap();
        assert!(list.protected && list.tasks.is_empty() && list.invalid_count() == 0);
        assert_eq!(before, s.snapshot());
    }
}

#[test]
fn protected_real_parents_and_domains_stop_creation_and_reference_checks() {
    let s = Sandbox::new();
    s.card("task/PARENT", "");
    s.card("archive/parent", "");
    s.guide("domains/AREA", "Private");
    s.shared(json!({"exclude":["PAREN?","ARE?"]}));
    let ws = s.open();
    let editor = ws.task_editor();
    let lang = Language::English;
    let folded = s.root().join("TASK").exists();
    let before = s.snapshot();
    let child = TaskId::new("child").unwrap();
    let parent = Change {
        parent: Some("parent".into()),
        ..Change::default()
    };
    if folded {
        for change in [
            &parent,
            &Change {
                domain: Some("area".into()),
                ..Change::default()
            },
        ] {
            assert!(editor.preview(&id(), change, None).is_err());
            assert!(editor.update(&id(), change, None).is_err());
            assert!(editor.create(&child, "general", lang, change).is_err());
        }
    } else {
        assert!(editor.preview(&id(), &parent, None).is_ok());
    }
    assert_eq!(before, s.snapshot());
}

#[test]
fn protected_aliases_do_not_surface_in_guides_or_direct_peer_reads() {
    let s = Sandbox::new();
    s.shared(json!({"links":{"peer":{"id":"other","path":"peer"}}}));
    s.put("PEER/workspace-kit.json", CONFIG.replace("studio", "other"));
    s.put(
        "skills/common-safe/skill.md",
        "---\ndescription: Private\n---\n",
    );
    s.local(json!({"exclude":["PEE?","skill.md"]}));
    let folded = s.root().join("TASK").exists();
    if !folded {
        s.put("peer/workspace-kit.json", CONFIG.replace("studio", "other"));
        s.guide("skills/common-safe", "Allowed");
    }
    let ws = s.open();
    let before = s.snapshot();
    let search = ws.find(None, "").unwrap();
    assert!(search.issues.is_empty());
    assert_eq!(search.items.len(), usize::from(!folded));
    assert!(!format!("{search:?}").contains("Private"));
    let peer = ws.linked().unwrap().remove(0);
    assert_eq!(peer.located, !folded);
    if folded {
        assert!(peer.path.is_none() && peer.declared.is_empty());
    }
    assert_eq!(s.snapshot(), before);
}
