//! Tools require a known domain for non-shared hyphenated IDs.
use crate::{
    CapabilityKind, Error, Issue, Result, Workspace,
    discovery::{Candidate, Catalog, Metadata, agents_metadata},
    domain, valid_id,
};

fn association(id: &str, domains: &[String]) -> Option<String> {
    if !id.contains('-') {
        return Some(String::new());
    }
    if let Some(suffix) = id.strip_prefix("common-") {
        return valid_id(suffix).then(String::new);
    }
    let (domain, suffix) = domain::prefix(id, domains)?;
    valid_id(suffix).then(|| domain.to_owned())
}

pub(crate) fn candidates(ws: &Workspace, catalog: &mut Catalog, domains: &[String]) {
    let scan = ws.scan("tools");
    catalog.issues.extend(scan.issues);
    for id in scan.names {
        let path = format!("tools/{id}/AGENTS.md");
        let Some(domain) = association(&id, domains) else {
            if !matches!(ws.guide(&path), Err(Error::Excluded)) {
                catalog
                    .issues
                    .push(Issue::UnknownDomain(format!("tools/{id}")));
            }
            continue;
        };
        catalog.add(
            ws,
            Candidate {
                kind: CapabilityKind::Tool,
                id,
                path,
                domain,
            },
        );
    }
}

pub(crate) fn metadata(ws: &Workspace, entry: &Candidate) -> Result<Metadata> {
    agents_metadata(ws, entry)
}
