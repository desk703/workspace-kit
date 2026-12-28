//! Compose per-type candidates. Inspect metadata only after selecting the query scope.
use crate::{CheckIssue, Error, Issue, Result, Workspace, brief, domain, lowercase, skill, tool};
use serde::Serialize;
use std::io::Read;

/// Maximum bytes inspected for a Domain or Tool description in AGENTS.md.
pub const AGENTS_HEADER_BYTES: u64 = 4096;

/// Category used to narrow [`Workspace::find`] results.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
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
    /// Associated domain ID when a visible domain matches.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub domain: String,
    /// Short description when available. Search does not inspect the entire body.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub description: String,
}

#[derive(Default)]
pub(crate) struct Catalog<'a> {
    scopes: &'a [&'a str],
    pub entries: Vec<Candidate>,
    // Safe to inspect during validation, never offer for use.
    pub check_only: Vec<Candidate>,
    pub issues: Vec<Issue>,
}

// An accessible entry has a path but may still have malformed metadata.
pub(crate) struct Candidate {
    pub kind: CapabilityKind,
    pub id: String,
    pub path: String,
    pub domain: String,
}

#[derive(Default)]
pub(crate) struct Metadata {
    pub description: String,
    pub problems: Vec<CheckIssue>,
}

impl Candidate {
    pub fn scope(&self) -> &str {
        if self.kind == CapabilityKind::Domain {
            &self.id
        } else {
            &self.domain
        }
    }
    pub fn read(&self, ws: &Workspace) -> Result<Metadata> {
        match self.kind {
            CapabilityKind::Domain => domain::metadata(ws, self),
            CapabilityKind::Tool => tool::metadata(ws, self),
            CapabilityKind::Skill => skill::metadata(ws, self),
        }
    }
    pub fn describe(self, description: &str) -> Capability {
        Capability {
            kind: self.kind.as_str(),
            id: self.id,
            path: self.path,
            domain: self.domain,
            description: brief(description, 120),
        }
    }
}

impl Catalog<'_> {
    pub fn add(&mut self, ws: &Workspace, candidate: Candidate, rejection: Option<Issue>) {
        if !self.scopes.is_empty()
            && (rejection.is_some() || !self.scopes.contains(&candidate.scope()))
        {
            return;
        }
        let access = ws.guide(&candidate.path);
        if matches!(access, Err(Error::Excluded)) {
            return;
        }
        let destination = if let Some(issue) = rejection {
            self.issues.push(issue);
            &mut self.check_only
        } else {
            &mut self.entries
        };
        match access {
            Err(error) => self.issues.push(Issue::Access {
                path: candidate.path,
                error,
            }),
            Ok(()) => destination.push(candidate),
        }
    }
}

impl Workspace {
    pub(crate) fn catalog<'a>(
        &self,
        kind: Option<CapabilityKind>,
        scopes: &'a [&'a str],
    ) -> (Catalog<'a>, Vec<String>) {
        let mut result = Catalog {
            scopes,
            ..Default::default()
        };
        let include = |k| kind.is_none_or(|selected| selected == k);
        let domains = domain::candidates(self, &mut result, include(CapabilityKind::Domain));
        if include(CapabilityKind::Skill) {
            skill::candidates(self, &mut result, &domains);
        }
        if include(CapabilityKind::Tool) {
            tool::candidates(self, &mut result, &domains);
        }
        (result, domains)
    }

    /// Search visible entry IDs and descriptions. Never search bodies or attached resources.
    pub fn find(&self, kind: Option<CapabilityKind>, query: &str) -> Result<Search> {
        self.checked_config()?;
        let (catalog, _) = self.catalog(kind, &[]);
        let mut search = Search {
            items: Vec::new(),
            issues: catalog.issues,
        };
        let skill_query = lowercase(&skill::normalized(query));
        let query = lowercase(query);
        for entry in catalog.entries {
            match entry.read(self) {
                Ok(data) => {
                    let id_matches = match entry.kind {
                        CapabilityKind::Skill => {
                            lowercase(&skill::normalized(&entry.id)).contains(&skill_query)
                        }
                        _ => lowercase(&entry.id).contains(&query),
                    };
                    if id_matches || lowercase(&data.description).contains(&query) {
                        search.items.push(entry.describe(&data.description));
                    }
                }
                Err(Error::Excluded) => (),
                Err(error) => search.issues.push(Issue::Access {
                    path: entry.path,
                    error,
                }),
            }
        }
        Ok(search)
    }
}

// Domain and Tool share the deliberately narrow AGENTS.md description convention.
pub(crate) fn agents_metadata(ws: &Workspace, item: &Candidate) -> Result<Metadata> {
    let bytes = ws.inspect_entry(&item.path, |dir, name| {
        let mut bytes = Vec::new();
        dir.reader(name)?
            .take(AGENTS_HEADER_BYTES)
            .read_to_end(&mut bytes)?;
        Ok(bytes)
    })?;
    let description = description(&bytes).unwrap_or_default().to_owned();
    let mut problems = Vec::new();
    if description.is_empty() {
        problems.push(CheckIssue::Description);
    }
    Ok(Metadata {
        description,
        problems,
    })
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

fn description(bytes: &[u8]) -> Option<&str> {
    let mut lines = bytes
        .split(|b| *b == b'\n')
        .map(|l| l.strip_suffix(b"\r").unwrap_or(l));
    if lines.next() != Some(b"---") {
        return None;
    }
    let mut description = None;
    for line in lines {
        if line == b"---" {
            return description;
        }
        if let Some(text) = line.strip_prefix(b"description:") {
            if description.is_some() {
                return None;
            }
            description = Some(guide_value(text)?);
        }
    }
    None
}
