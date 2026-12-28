use crate::{
    CheckIssue, Config, Directory, Error, RegistrationIssue, Result, Validation, Workspace,
    config::{Link, SHARED},
};
use serde::Serialize;
use std::path::{Path, PathBuf};
/// Result of comparing a direct peer's shared marker with its declared identity.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum LinkState {
    /// The peer marker declares the expected ID.
    Verified,
    /// The peer marker is readable but declares a different ID.
    Mismatch,
    /// The selected location or marker could not be verified.
    Unavailable,
}

/// A missing target may retain its declared destination. Only a matching
/// shared marker yields Verified.
#[derive(Debug, Serialize)]
pub struct LinkedWorkspace {
    /// Link key in the current workspace.
    pub name: String,
    /// Expected workspace ID from the declaration.
    pub id: String,
    /// Shared destination before any local override, empty if withheld.
    pub declared: String,
    /// A local mapping overrides the shared destination.
    pub mapped: bool,
    /// A peer ID was read. Check [`Self::state`] before trusting the match.
    pub located: bool,
    /// Outcome of the ID comparison.
    pub state: LinkState,
    /// Resolved destination when available. A missing target may still have a path.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub path: Option<PathBuf>,
}

impl Workspace {
    // Normalize lexically. Canonicalizing here would silently follow mapped symlinks.
    pub(crate) fn target(&self, name: &str) -> Result<PathBuf> {
        crate::files::clean_absolute(&self.root.join(name))
    }

    pub(crate) fn mapped_directory(
        &self,
        path: &std::path::Path,
        marker: &str,
    ) -> Result<Directory> {
        let common = self
            .root
            .ancestors()
            .find(|p| path.starts_with(p))
            .ok_or(Error::UnsafePath)?;
        let suffix = path.strip_prefix(common).map_err(|_| Error::UnsafePath)?;
        for part in suffix.iter() {
            self.config.allow(part.to_str().ok_or(Error::UnsafePath)?)?;
        }
        self.config.allow(marker)?;
        let dir = Directory::mapped(path, common, &self.config)?;
        dir.allow_entry(marker, &self.config)?;
        Ok(dir)
    }

    /// Inspect only the direct peer's shared marker. Overrides replace the
    /// declaration even when a target is absent, excluded or has a different ID.
    pub fn linked(&self) -> Result<Vec<LinkedWorkspace>> {
        self.checked_config()?;
        let mut rows = Vec::new();
        for (name, link) in &self.config.links {
            let local = self.config.local.links.get(name);
            let mut row = LinkedWorkspace {
                name: name.clone(),
                id: link.id.clone(),
                mapped: local.is_some(),
                located: false,
                declared: if self.config.allow(&link.path).is_ok() {
                    link.path.clone()
                } else {
                    String::new()
                },
                state: LinkState::Unavailable,
                path: None,
            };
            if let Ok(path) = self.target(local.unwrap_or(&link.path)) {
                match self
                    .mapped_directory(&path, "workspace-kit.json")
                    .and_then(|dir| Config::linked_id(&dir))
                {
                    Ok(id) => {
                        row.located = true;
                        row.state = if id == link.id {
                            LinkState::Verified
                        } else {
                            LinkState::Mismatch
                        };
                        row.path = Some(path);
                    }
                    Err(Error::Excluded) if local.is_none() => row.declared.clear(),
                    Err(e) if e.missing() => row.path = Some(path),
                    Err(_) => (),
                }
            }
            rows.push(row);
        }
        Ok(rows)
    }

    /// Register a direct peer by shared ID. Relative paths start at this workspace.
    pub fn link_workspace(&mut self, key: &str, target: &Path) -> Result<()> {
        self.edit_shared(key, |ws, shared| {
            if ws.config.local.links.contains_key(key) {
                return Err(RegistrationIssue::LocalLink.into());
            }
            if shared.links.contains_key(key) {
                return Err(RegistrationIssue::Duplicate(key.into()).into());
            }
            let target = target
                .to_str()
                .filter(|s| !s.trim().is_empty())
                .ok_or(Error::UnsafePath)?;
            let target = ws.target(target)?;
            let peer = ws.mapped_directory(&target, SHARED)?;
            let id = Config::linked_id(&peer)?;
            let path = relative(&ws.root, &target)?;
            shared.links.insert(key.into(), Link { id, path });
            Ok(())
        })
    }
    /// Remove only the declaration. A local override must be cleared first.
    pub fn unlink_workspace(&mut self, key: &str) -> Result<()> {
        self.edit_shared(key, |ws, shared| {
            if ws.config.local.links.contains_key(key) {
                return Err(RegistrationIssue::LocalLink.into());
            }
            shared
                .links
                .remove(key)
                .ok_or_else(|| RegistrationIssue::MissingLink(key.into()))?;
            Ok(())
        })
    }
    pub(crate) fn check_links(&self, report: &mut Validation) -> Result<()> {
        for key in self.config.local.links.keys() {
            if !self.config.links.contains_key(key) {
                report.add(
                    "workspace-kit.local.json",
                    CheckIssue::UnregisteredLink(key.clone()),
                );
            }
        }
        for link in self.linked()? {
            if link.state != LinkState::Verified {
                report.add(link.name, CheckIssue::Link(link.state));
            }
        }
        Ok(())
    }
}
fn relative(root: &Path, target: &Path) -> Result<String> {
    let (up, base) = root
        .ancestors()
        .enumerate()
        .find(|(_, dir)| target.starts_with(dir))
        .ok_or(Error::UnsafePath)?;
    let mut pieces = vec![".."; up];
    for component in target
        .strip_prefix(base)
        .map_err(|_| Error::UnsafePath)?
        .iter()
    {
        pieces.push(component.to_str().ok_or(Error::UnsafePath)?);
    }
    Ok(pieces.join("/"))
}
