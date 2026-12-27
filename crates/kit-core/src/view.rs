use crate::{
    Detail, Error, Issue, Repository, Result, Summary, Warning, Workspace, card::brief, lowercase,
    valid_id,
};
use serde::Serialize;

/// Category used to narrow [`Workspace::find`] results.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CapabilityKind {
    /// Domain guidance under `domains/`.
    Domain,
    /// Reusable instructions under `skills/`.
    Skill,
    /// Tool guidance under `tools/`.
    Tool,
}
impl CapabilityKind {
    /// Return the singular, lowercase kind used by the CLI.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Domain => "domain",
            Self::Skill => "skill",
            Self::Tool => "tool",
        }
    }
}

/// Find results can be incomplete independently of whether a keyword matched.
#[derive(Debug, Default)]
pub struct Search {
    /// Visible matches in the requested category.
    pub items: Vec<Capability>,
    /// Problems encountered during discovery. Check these before treating no matches as definitive.
    pub issues: Vec<Issue>,
}

/// A discoverable guide, with metadata only. Discovery never runs the guide.
#[derive(Serialize, Debug)]
pub struct Capability {
    /// Canonical kind returned by [`CapabilityKind::as_str`].
    pub kind: &'static str,
    /// Directory name within this category.
    pub id: String,
    /// Workspace-relative guide location.
    pub path: String,
    /// Associated domain ID when declared.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub domain: String,
    /// Short description when available. Search does not inspect the entire body.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub description: String,
}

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

#[derive(Default)]
pub(crate) struct GuideFields {
    pub description: String,
    pub name: String,
}

fn guide_value(bytes: &[u8]) -> Option<&str> {
    let text = std::str::from_utf8(bytes).ok()?.trim();
    if text.chars().any(char::is_control) || text.starts_with(['|', '>', '#', '[', '{']) {
        return None;
    }
    if let Some(quote @ ('\'' | '"')) = text.chars().next() {
        return Some(text[1..].strip_suffix(quote)?.trim());
    }
    Some(text)
}

fn fields(bytes: &[u8]) -> GuideFields {
    let mut lines = bytes
        .split(|b| *b == b'\n')
        .map(|l| l.strip_suffix(b"\r").unwrap_or(l));
    if lines.next() != Some(b"---") {
        return GuideFields::default();
    }
    let mut description = None;
    let mut name: Option<&str> = None;
    for line in lines {
        if line == b"---" {
            return GuideFields {
                description: brief(description.unwrap_or_default(), 120),
                name: name.unwrap_or_default().to_owned(),
            };
        }
        let (slot, value) = if let Some(text) = line.strip_prefix(b"description:") {
            (&mut description, text)
        } else if let Some(text) = line.strip_prefix(b"name:") {
            (&mut name, text)
        } else {
            continue;
        };
        // A repeated field is ambiguous even if its first value was empty.
        *slot = Some(if slot.is_some() {
            ""
        } else {
            guide_value(value).unwrap_or_default()
        });
    }
    GuideFields::default()
}

fn domain_for<'a>(id: &'a str, domains: &[String]) -> Option<&'a str> {
    if !id.contains('-') {
        return Some("");
    }
    if let Some(suffix) = id.strip_prefix("common-") {
        return valid_id(suffix).then_some("");
    }
    for (pos, _) in id.rmatch_indices('-') {
        let prefix = &id[..pos];
        if domains.binary_search_by(|d| d.as_str().cmp(prefix)).is_ok() {
            return valid_id(&id[pos + 1..]).then_some(prefix);
        }
    }
    None
}

impl Workspace {
    pub(crate) fn guide(&self, path: &str) -> Result<()> {
        self.inspect_entry(path, crate::Directory::check_file)
    }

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

    pub(crate) fn catalog(
        &self,
        kind: Option<CapabilityKind>,
        priority: &[&str],
    ) -> (Search, Vec<String>) {
        use CapabilityKind::*;
        let mut result = Search::default();
        let mut domains = Vec::new();
        for (group, dir, guide) in [
            (Domain, "domains", "AGENTS.md"),
            (Skill, "skills", "SKILL.md"),
            (Tool, "tools", "AGENTS.md"),
        ] {
            if group != Domain && kind.is_some_and(|k| k != group) {
                continue;
            }
            let scan = self.scan(dir);
            result.issues.extend(scan.issues);
            if group == Domain {
                domains = scan.names.clone();
                if kind.is_some_and(|k| k != Domain) {
                    continue;
                }
            }
            for id in scan.names {
                let path = format!("{dir}/{id}/{guide}");
                let access = self.guide(&path);
                if matches!(access, Err(Error::Excluded)) {
                    continue;
                }
                let domain = if group == Domain {
                    ""
                } else {
                    let Some(domain) = domain_for(&id, &domains) else {
                        result
                            .issues
                            .push(Issue::UnknownDomain(format!("{dir}/{id}")));
                        continue;
                    };
                    domain
                };
                let key = if group == Domain { id.as_str() } else { domain };
                if !priority.is_empty() && !priority.contains(&key) {
                    continue;
                }
                if let Err(error) = access {
                    result.issues.push(Issue::Access { path, error });
                    continue;
                }
                result.items.push(Capability {
                    kind: group.as_str(),
                    domain: domain.into(),
                    id,
                    path,
                    description: String::new(),
                });
            }
        }
        (result, domains)
    }

    pub(crate) fn guide_fields(&self, item: &Capability) -> GuideFields {
        self.inspect_entry(&item.path, crate::Directory::guide_prefix)
            .map(|prefix| fields(&prefix))
            .unwrap_or_default()
    }

    fn describe(&self, item: &mut Capability) {
        item.description = self.guide_fields(item).description;
    }

    /// Search all visible entries by ID or bounded description, never by body.
    /// An empty query selects every entry of the requested kind.
    pub fn find(&self, kind: Option<CapabilityKind>, query: &str) -> Result<Search> {
        self.checked_config()?;
        let (mut result, _) = self.catalog(kind, &[]);
        let query = lowercase(query);
        result.items.retain_mut(|item| {
            self.describe(item);
            item.id.contains(&query) || lowercase(&item.description).contains(&query)
        });
        Ok(result)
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
        if !catalog.issues.is_empty() {
            view.warnings.push(Warning::SkippedCapabilities);
        }
        view.more = catalog.items.len() > 6;
        // Round-robin by kind within each priority. No guide is opened before
        // its name has made the six-item preview.
        let mut ranked = Vec::new();
        let mut counters = std::collections::HashMap::new();
        for item in catalog.items {
            let key = if item.kind == "domain" {
                item.id.as_str()
            } else {
                item.domain.as_str()
            };
            let group = priority.iter().position(|&entry| entry == key).unwrap_or(0);
            let count = counters.entry((group, item.kind)).or_insert(0);
            ranked.push(((group, *count), item));
            *count += 1;
        }
        ranked.sort_by_key(|(rank, _)| *rank);
        for (_, mut item) in ranked.into_iter().take(6) {
            self.describe(&mut item);
            view.capabilities.push(item);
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
            ("templates", _) => "templates",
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
        for dir in ["context", "skills", "tools", "templates/task"] {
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
