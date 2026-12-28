use crate::{Capability, Detail, Error, Repository, Result, Summary, Warning, Workspace};
/// Startup preview. A task view contains its metadata and summary, never its raw body.
#[derive(Debug)]
pub struct View {
    /// Selected location category, such as `workspace`, `tasks` or `task`.
    pub scope: &'static str,
    /// Current task metadata and handoff when inside an active task directory.
    pub task: Option<(Detail, Summary)>,
    /// Applicable instruction files in order from the root to the current location.
    pub rules: Vec<String>,
    /// Additional guides and directories relevant to this location.
    pub entries: Vec<String>,
    /// At most six capabilities selected for the startup preview.
    pub capabilities: Vec<Capability>,
    /// More capabilities are available through [`Workspace::find`].
    pub more: bool,
    /// Startup diagnostics, including any warnings extracted from the task summary.
    pub warnings: Vec<Warning>,
    /// Checkout hints for the current task. Startup does not invoke Git.
    pub repositories: Vec<Repository>,
}

impl Workspace {
    fn entry(&self, view: &mut View, dir: &str, required: bool) {
        match self.directory(dir) {
            Ok(_) => {
                let guide = format!("{dir}/AGENTS.md");
                if self.guide(&guide).is_ok() && !view.rules.contains(&guide) {
                    view.entries.push(guide);
                } else {
                    view.entries.push(format!("{dir}/"));
                }
            }
            Err(Error::Excluded) => (),
            Err(e) if e.missing() && !required => (),
            Err(e) => view.warnings.push(Warning::Access(e.to_string())),
        }
    }

    fn preview_capabilities(&self, view: &mut View, domain: Option<&str>) {
        let priority: Vec<&str> = if let Some((detail, _)) = &view.task {
            detail.task.domains().chain(std::iter::once("")).collect()
        } else if let Some(id) = domain {
            vec![id, ""]
        } else {
            Vec::new()
        };
        let (catalog, domains) = self.catalog(None, &priority);
        for issue in &catalog.issues {
            let warning = match issue {
                crate::Issue::AmbiguousSkill(_) => Warning::AmbiguousSkills,
                _ => Warning::SkippedCapabilities,
            };
            if !view.warnings.contains(&warning) {
                view.warnings.push(warning);
            }
        }

        // Round-robin by kind within each priority. No guide is opened before
        // its name has made the six-item preview.
        let mut ranked = Vec::new();
        let mut counters = std::collections::HashMap::new();
        for item in catalog.entries {
            let key = item.scope();
            let group = priority.iter().position(|&entry| entry == key).unwrap_or(0);
            let count = counters.entry((group, item.kind)).or_insert(0);
            ranked.push(((group, *count), item));
            *count += 1;
        }
        ranked.sort_by_key(|(rank, _)| *rank);
        view.more = ranked.len() > 6;
        for (_, item) in ranked.into_iter().take(6) {
            match item.read(self) {
                Ok(data) => view.capabilities.push(item.describe(&data.description)),
                Err(_) if !view.warnings.contains(&Warning::SkippedCapabilities) => {
                    view.warnings.push(Warning::SkippedCapabilities)
                }
                Err(_) => (),
            }
        }
        if matches!(view.scope, "workspace" | "domains") {
            for id in domains.iter().take(12) {
                self.entry(view, &format!("domains/{id}"), true);
            }
            if domains.len() > 12 {
                view.entries.push("domains/".into());
            }
        }
    }

    /// Select the caller's location and inspect its guides. Opening a task never
    /// scans its siblings. Only the root, domains and task scopes preview capabilities.
    pub fn view(&self) -> Result<View> {
        self.checked_config()?;
        let mut parts = self.location.split('/');
        let first = parts.next().unwrap_or("");
        let second = parts.next();
        let scope = match (first, second) {
            ("task", Some(_)) => "task",
            ("task", None) => "tasks",
            ("archive", _) => "archive",
            ("domains", Some(_)) => "domain",
            ("domains", None) => "domains",
            ("skills", _) => "skills",
            ("tools", _) => "tools",
            ("context", _) => "context",
            ("repos", _) => "repos",
            _ => "workspace",
        };
        let mut v = View {
            scope,
            task: None,
            rules: Vec::new(),
            entries: Vec::new(),
            capabilities: Vec::new(),
            more: false,
            warnings: Vec::new(),
            repositories: Vec::new(),
        };
        let mut rule = |path: String, required: bool| match self.guide(&path) {
            Ok(()) => v.rules.push(path),
            Err(e) if e.missing() && !required => (),
            Err(e) => v.warnings.push(Warning::Access(e.to_string())),
        };
        rule("AGENTS.md".into(), true);
        if self.location != "." {
            if self.location.contains([':', '\\']) {
                return Err(Error::Outside);
            }
            let mut prefix = String::new();
            for (index, part) in self.location.split('/').enumerate() {
                prefix.push_str(part);
                prefix.push('/');
                rule(format!("{prefix}AGENTS.md"), index == 1 && first == "task");
            }
        }
        for dir in ["context", "skills", "tools"] {
            self.entry(&mut v, dir, dir == "context");
        }
        if scope == "task" {
            let id = self.task_at_location()?;
            let mut detail = self.read_at("task", &id)?;
            let mut summary = detail.summary()?;
            v.warnings.append(&mut summary.warnings);
            detail.body = None;
            for domain in detail.task.domains() {
                self.entry(&mut v, &format!("domains/{domain}"), true);
            }
            for dir in ["docs", "test", "output", "local", "repos"] {
                self.entry(&mut v, &format!("task/{}/{dir}", id.as_str()), false);
            }
            v.repositories = self.repositories(&detail.task)?;
            v.task = Some((detail, summary));
        }
        if scope == "domain" {
            if let Some(domain) = second {
                self.entry(&mut v, &format!("domains/{domain}"), true);
            }
            self.preview_capabilities(&mut v, second);
        } else if matches!(scope, "task" | "workspace" | "domains") {
            self.preview_capabilities(&mut v, None);
        }
        Ok(v)
    }
}
