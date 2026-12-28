//! Domain identity, directory lookup and entry discovery.
use crate::{
    CapabilityKind, Directory, Result, Workspace,
    discovery::{Candidate, Catalog, Metadata, agents_metadata},
};

impl Workspace {
    pub(crate) fn domain_directory(&self, id: &str) -> Result<Directory> {
        self.directory(&format!("domains/{id}"))
    }
}

pub(crate) fn candidates(ws: &Workspace, catalog: &mut Catalog, include: bool) -> Vec<String> {
    let scan = ws.scan("domains");
    catalog.issues.extend(scan.issues);
    if include {
        for id in &scan.names {
            catalog.add(
                ws,
                Candidate {
                    kind: CapabilityKind::Domain,
                    id: id.clone(),
                    path: format!("domains/{id}/AGENTS.md"),
                    domain: String::new(),
                },
                None,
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
