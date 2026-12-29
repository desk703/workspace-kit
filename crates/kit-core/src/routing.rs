//! Opt-in read-only traversal. Never follow directory paths supplied by
//! a synchronized catalog or infer an edge from a repository registration.
use crate::{
    CheckIssue, Error, LinkState, Result, Validation, Workspace,
    config::repository,
    lowercase,
    todo::{TodoError, line},
    valid_id,
};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, HashSet, VecDeque},
    path::PathBuf,
};
const PROFILE: &str = "workspace-routing.json";
pub(crate) const CATALOG: &str = ".routes.json";
const MAX_NODES: usize = 128;

#[derive(Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Profile {
    workspace_id: String,
    #[serde(default)]
    description: String,
    #[serde(default)]
    topics: Vec<String>,
    #[serde(default)]
    owns: Vec<String>,
}
impl Profile {
    fn valid(&self) -> bool {
        valid_id(&self.workspace_id)
            && (self.description.is_empty() || line(&self.description))
            && self.topics.iter().all(|s| line(s))
            && self.owns.iter().all(|s| repository(s))
    }
}
#[derive(Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Catalog {
    workspaces: Vec<Profile>,
    #[serde(default)]
    links: BTreeMap<String, Vec<String>>,
}
impl Catalog {
    fn check(&self) -> Result<()> {
        let mut ids = HashSet::new();
        if self.workspaces.len() > MAX_NODES
            || !self
                .workspaces
                .iter()
                .all(|p| p.valid() && ids.insert(&p.workspace_id))
            || self.links.iter().any(|(from, targets)| {
                !valid_id(from) || targets.iter().any(|to| !ids.contains(to))
            })
        {
            return Err(TodoError::Invalid.into());
        }
        Ok(())
    }
}

fn parse_catalog(text: Option<&str>) -> Result<Catalog> {
    let catalog: Catalog = match text {
        Some(data) if data.len() <= 64 << 10 => {
            serde_json::from_str(data).map_err(|_| TodoError::Invalid)?
        }
        Some(_) => return Err(Error::TooLarge),
        None => Catalog::default(),
    };
    catalog.check()?;
    Ok(catalog)
}

pub(crate) fn snapshot(text: Option<&str>, store: &str) -> Result<String> {
    let catalog = parse_catalog(text)?;
    serde_json::to_string(&(store, crate::todo::timestamp(), catalog))
        .map_err(|_| TodoError::Invalid.into())
}

#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Candidate {
    pub workspace_id: String,
    pub description: String,
    pub via: Vec<String>,
    pub score: u16,
    pub reasons: Vec<String>,
    /// Present for a verified local checkout only.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub root: Option<PathBuf>,
}

#[derive(Serialize, Default, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Routes {
    pub candidates: Vec<Candidate>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub catalog_synced_at: Option<u64>,
    pub warnings: Vec<String>,
    pub incomplete: bool,
    pub recommended: Option<String>,
}

fn rank(
    profile: &Profile,
    ws: Option<&Workspace>,
    via: Vec<String>,
    query: &str,
    repo: Option<&str>,
) -> Candidate {
    let mut reasons = vec![];
    let mut score = 0;
    let mut hit = |points, reason: &str| {
        score += points;
        reasons.push(reason.into())
    };
    if let Some(name) = repo {
        if profile.owns.iter().any(|r| r.eq_ignore_ascii_case(name)) {
            hit(100, "owns")
        }
        if ws.is_some_and(|w| {
            w.config
                .repositories
                .values()
                .any(|r| r.eq_ignore_ascii_case(name))
        }) {
            hit(20, "registered")
        }
    }
    if !query.is_empty() {
        if profile.topics.iter().any(|t| query.contains(&lowercase(t))) {
            hit(50, "topic")
        }
        if query.contains(&profile.workspace_id) {
            hit(10, "workspaceId")
        }
        if query
            .split_whitespace()
            .any(|part| lowercase(&profile.description).contains(part))
        {
            hit(5, "description")
        }
    }
    Candidate {
        workspace_id: profile.workspace_id.clone(),
        description: profile.description.clone(),
        via,
        score,
        reasons,
        root: ws.map(|w| w.root().into()),
    }
}

impl Workspace {
    fn profile(&self) -> Result<Profile> {
        let text = match self.inspect_entry(PROFILE, |dir, name| dir.read(name, 64 << 10)) {
            Ok((text, _)) => text,
            Err(e) if e.missing() || matches!(e, Error::Excluded) => {
                return Ok(Profile {
                    workspace_id: self.id().as_str().into(),
                    description: self.name().to_owned(),
                    ..Default::default()
                });
            }
            Err(e) => return Err(e),
        };
        if !text.trim_start().starts_with('{') {
            return Err(TodoError::Invalid.into());
        }
        let profile: Profile = serde_json::from_str(&text).map_err(|_| TodoError::Invalid)?;
        if !profile.valid() || profile.workspace_id != self.id().as_str() {
            return Err(TodoError::Invalid.into());
        }
        Ok(profile)
    }
    pub(crate) fn check_routing(&self, report: &mut Validation) {
        if let Err(e) = self.profile() {
            report.add(PROFILE, CheckIssue::Routing(e))
        }
    }
    fn catalog_snapshot(&self, store: Option<&str>) -> Result<(Option<u64>, Catalog)> {
        if let Some(id) = store {
            let data = match self.read_local(CATALOG) {
                Err(e) if e.missing() => return Ok((None, Catalog::default())),
                result => result?,
            };
            let (bound, at, catalog): (String, u64, Catalog) =
                serde_json::from_str(&data).map_err(|_| TodoError::Invalid)?;
            if bound == id {
                catalog.check()?;
                return Ok((Some(at), catalog));
            }
        }
        Ok((None, Catalog::default()))
    }

    /// A shared edge or responsibility may have changed since the offline query.
    /// Check the same snapshot used as the parent of the conditional write.
    pub(crate) fn check_publish_route(
        &self,
        target: &str,
        store: &dyn crate::todo::TodoStore,
    ) -> Result<()> {
        let (_, cached) = self.catalog_snapshot(Some(store.identity()))?;
        if cached.workspaces.iter().any(|p| p.workspace_id == target)
            && cached != parse_catalog(store.routes()?.as_deref())?
        {
            return Err(TodoError::RouteChanged.into());
        }
        Ok(())
    }

    /// Rank the current workspace and reachable peers. A tie, duplicate clone
    /// or incomplete traversal must not silently select a write destination.
    pub fn routes(
        &self,
        query: &str,
        repo: Option<&str>,
        depth: usize,
        store: Option<&str>,
    ) -> Result<Routes> {
        self.checked_config()?;
        if depth > 8 || repo.is_some_and(|s| !repository(s)) {
            return Err(TodoError::Invalid.into());
        }
        let (catalog_synced_at, catalog) = self.catalog_snapshot(store)?;
        let query = lowercase(query.trim());
        let mut out = Routes {
            catalog_synced_at,
            ..Default::default()
        };
        let mut roots = HashSet::from([self.root().to_owned()]);
        let mut local_ids = HashSet::new();
        let mut queue = VecDeque::from([(
            Self::open(self.root())?,
            vec![self.id().as_str().to_string()],
        )]);
        let mut virtual_edges = VecDeque::new();
        while let Some((ws, via)) = queue.pop_front() {
            let id = ws.id().as_str();
            if !local_ids.insert(id.to_owned()) {
                out.warnings.push(format!("{id}: multiple checkouts"));
            }
            let profile = match ws.profile() {
                Ok(p) => p,
                Err(e) if via.len() == 1 => return Err(e),
                Err(_) => {
                    out.warnings.push(format!("{id}: invalid profile"));
                    continue;
                }
            };
            let mut candidate = rank(&profile, Some(&ws), via.clone(), &query, repo);
            if !query.is_empty() {
                let domains = ws.find(Some(crate::CapabilityKind::Domain), "")?;
                if !domains.issues.is_empty() {
                    out.warnings.push(format!("{id}: incomplete domains"))
                }
                if let Some(domain) = domains
                    .items
                    .iter()
                    .find(|d| query.contains(&d.id) || lowercase(&d.description).contains(&query))
                {
                    candidate.score += 15;
                    candidate.reasons.push(format!("domain/{}", domain.id));
                }
            }
            out.candidates.push(candidate);
            if via.len() > depth {
                continue;
            }
            for link in ws.linked()? {
                if link.state != LinkState::Verified {
                    out.warnings
                        .push(format!("{id}/{}: {:?}", link.name, link.state));
                    continue;
                }
                let Some(path) = link.path else { continue };
                if roots.contains(&path) {
                    continue;
                }
                if roots.len() >= MAX_NODES {
                    out.warnings.push("workspace limit".into());
                    break;
                }
                match Self::open(&path) {
                    Ok(peer) if peer.id().as_str() == link.id && peer.root() == path => {
                        roots.insert(path);
                        let mut chain = via.clone();
                        chain.push(link.id);
                        queue.push_back((peer, chain));
                    }
                    _ => out
                        .warnings
                        .push(format!("{id}/{}: unavailable", link.name)),
                }
            }
            virtual_edges.push_back(via);
        }
        // Catalog edges are IDs only. A verified local profile takes priority.
        let mut visited = local_ids;
        while let Some(via) = virtual_edges.pop_front() {
            if via.len() > depth {
                continue;
            }
            let Some(edges) = catalog.links.get(via.last().unwrap()) else {
                continue;
            };
            for id in edges {
                if !visited.insert(id.clone()) {
                    continue;
                }
                let profile = catalog
                    .workspaces
                    .iter()
                    .find(|p| p.workspace_id == *id)
                    .ok_or(TodoError::Invalid)?;
                let mut chain = via.clone();
                chain.push(id.clone());
                out.candidates
                    .push(rank(profile, None, chain.clone(), &query, repo));
                virtual_edges.push_back(chain);
            }
        }
        out.incomplete = !out.warnings.is_empty();
        out.candidates.sort_by(|a, b| {
            b.score
                .cmp(&a.score)
                .then(a.via.len().cmp(&b.via.len()))
                .then(a.workspace_id.cmp(&b.workspace_id))
        });
        if !out.incomplete
            && let Some(best) = out.candidates.first()
            && best.score > 0
            && out.candidates.get(1).is_none_or(|c| c.score < best.score)
        {
            out.recommended = Some(best.workspace_id.clone());
        }
        self.checked_config()?;
        Ok(out)
    }
}
