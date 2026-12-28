use crate::{Directory, Result, Workspace};
impl Workspace {
    pub(crate) fn domain_directory(&self, id: &str) -> Result<Directory> {
        self.directory(&format!("domains/{id}"))
    }
}

use crate::{
    CapabilityKind,
    discovery::{Candidate, Catalog, Metadata, agents_metadata},
};
pub(crate) fn candidates(ws: &Workspace, catalog: &mut Catalog, include: bool) -> Vec<String> {
    let scan = ws.scan("domains");
    catalog.issues.extend(scan.issues);
    if include {
        for id in &scan.names {
            catalog.add(
                ws,
                CapabilityKind::Domain,
                id.clone(),
                format!("domains/{id}/AGENTS.md"),
                Some(String::new()),
            );
        }
    }
    scan.names
}

/// Only whole prefixes qualify. A longer known domain takes precedence.
pub(crate) fn prefix<'a>(id: &'a str, domains: &[String]) -> Option<(&'a str, &'a str)> {
    id.rmatch_indices('-').find_map(|(at, _)| {
        let prefix = &id[..at];
        domains
            .binary_search_by(|d| d.as_str().cmp(prefix))
            .ok()
            .map(|_| (prefix, &id[at + 1..]))
    })
}

pub(crate) fn metadata(ws: &Workspace, entry: &Candidate) -> Result<Metadata> {
    agents_metadata(ws, entry)
}
