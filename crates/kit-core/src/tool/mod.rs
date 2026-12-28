//! Tools require a known domain for non-shared hyphenated IDs.
use crate::{
    CapabilityKind, Issue, Result, Workspace,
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
        let domain = association(&id, domains);
        let rejection = domain
            .is_none()
            .then(|| Issue::UnknownDomain(format!("tools/{id}")));
        catalog.add(
            ws,
            Candidate {
                kind: CapabilityKind::Tool,
                id,
                path,
                domain: domain.unwrap_or_default(),
            },
            rejection,
        );
    }
}

pub(crate) fn metadata(ws: &Workspace, entry: &Candidate) -> Result<Metadata> {
    agents_metadata(ws, entry)
}
