//! A bounded view of declared links. Repository registrations are leaves.
use crate::{Error, LinkState, Result, Workspace};
use serde::Serialize;
use std::{collections::BTreeMap, path::PathBuf};

/// One node in an explicitly requested workspace tree. Unverified peers
/// expose only their declared ID, link key and verification state.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkspaceTree {
    pub id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub link: Option<String>,
    pub state: LinkState,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub name: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub description: String,
    pub repositories: BTreeMap<String, String>,
    pub children: Vec<Self>,
    pub repeated: bool,
    pub truncated: bool,
    pub incomplete: bool,
}

impl Workspace {
    /// Include the current workspace at depth zero. Expand the same checkout
    /// again only if a shorter path gives it more remaining depth.
    pub fn tree(&self, depth: usize) -> Result<WorkspaceTree> {
        if depth > 8 {
            return Err(Error::InvalidChange);
        }
        self.checked_config()?;
        let mut root = WorkspaceTree::node(self.id().as_str().into(), None, LinkState::Verified);
        let mut budget = 256;
        root.expand(self, depth, &mut BTreeMap::new(), &mut budget)?;
        self.checked_config()?;
        Ok(root)
    }
}

impl WorkspaceTree {
    fn node(id: String, link: Option<String>, state: LinkState) -> Self {
        Self {
            id,
            link,
            state,
            name: String::new(),
            description: String::new(),
            repositories: BTreeMap::new(),
            children: Vec::new(),
            repeated: false,
            truncated: false,
            incomplete: state != LinkState::Verified,
        }
    }

    fn expand(
        &mut self,
        ws: &Workspace,
        depth: usize,
        seen: &mut BTreeMap<PathBuf, usize>,
        budget: &mut usize,
    ) -> Result<()> {
        self.name = ws.name().to_owned();
        self.description = ws.config.description.clone();
        if seen
            .get(ws.root())
            .is_some_and(|previous| *previous >= depth || ws.config.links.is_empty())
        {
            self.repeated = true;
            return Ok(());
        }
        seen.insert(ws.root().into(), depth);
        self.repositories = ws.config.repositories.clone();
        if depth == 0 {
            self.truncated = !ws.config.links.is_empty();
            return Ok(());
        }
        for link in ws.linked()? {
            if *budget == 0 {
                self.truncated = true;
                self.incomplete = true;
                break;
            }
            *budget -= 1;
            let mut child = Self::node(link.id, Some(link.name), link.state);
            if child.state == LinkState::Verified {
                let peer = link.path.as_deref().and_then(|p| {
                    Workspace::open(p)
                        .ok()
                        .filter(|w| w.root() == p && w.id().as_str() == child.id)
                });
                if !peer.is_some_and(|peer| child.expand(&peer, depth - 1, seen, budget).is_ok()) {
                    child = Self::node(child.id, child.link, LinkState::Unavailable);
                }
            }
            self.incomplete |= child.incomplete;
            self.children.push(child);
        }
        Ok(())
    }
}
