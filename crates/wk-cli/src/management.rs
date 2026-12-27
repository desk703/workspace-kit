//! Command selection and output. Core owns registration and checkout decisions.
use crate::{Command, Options, output::Output};
use kit_core::{Error, RegistrationIssue, TaskId, Workspace};
use serde_json::json;
use std::path::Path;

impl Command {
    pub(super) fn checkout(self) -> bool {
        matches!(self, Self::RepoList | Self::RepoPath | Self::RepoStatus)
    }
    pub(super) fn management(self) -> bool {
        self.checkout()
            || matches!(
                self,
                Self::RepoAdd | Self::RepoRemove | Self::Link | Self::Unlink | Self::CheckList
            )
    }
}

impl Options {
    fn checkout_task(&self, ws: &Workspace, explicit: bool) -> Result<Option<TaskId>, Error> {
        if let Some(id) = &self.task {
            return TaskId::new(id).map(Some);
        }
        // An explicit root inside the very same task must not silently select
        // the shared checkout. Never inherit a task from a different root.
        let discovered;
        let context = if explicit {
            let cwd = std::env::current_dir()?.canonicalize()?;
            if !cwd
                .strip_prefix(ws.root())
                .is_ok_and(|p| p.starts_with("task") || p.starts_with("archive"))
            {
                return Ok(None);
            }
            discovered = Workspace::discover(&cwd).map_err(|_| RegistrationIssue::TaskRequired)?;
            if discovered.root() != ws.root() {
                return Err(RegistrationIssue::TaskRequired.into());
            }
            &discovered
        } else {
            ws
        };
        if context.location().starts_with("archive/") {
            return Err(RegistrationIssue::TaskRequired.into());
        }
        if context.location().starts_with("task/") {
            return context.current_task().map(Some);
        }
        Ok(None)
    }
    pub(super) fn manage(&self, ws: &mut Workspace, explicit: bool) -> Result<String, Error> {
        use Command::*;
        let key = self.id.as_deref().unwrap_or_default();
        let arg = self.argument.as_deref().unwrap_or_default();
        match self.command {
            RepoAdd => ws.add_repository(key, arg)?,
            RepoRemove => ws.remove_repository(key)?,
            Link => ws.link_workspace(key, Path::new(arg))?,
            Unlink => ws.unlink_workspace(key)?,
            _ => {}
        }
        let out = Output {
            ws,
            lang: self.lang,
            json: self.json,
        };
        match self.command {
            RepoAdd | RepoRemove => Ok(out.pairs(
                ws.registrations()?
                    .iter()
                    .map(|(k, v)| (k.as_str(), v.as_str())),
            )),
            CheckList => Ok(out.pairs(ws.checks()?.into_iter())),
            Link | Unlink => Ok(out.links(ws.linked()?)),
            _ => {
                let task = self.checkout_task(ws, explicit)?;
                let name = self.id.as_deref().filter(|s| !s.is_empty());
                let rows = if self.command == RepoStatus {
                    ws.repository_status(name, task.as_ref())?
                } else {
                    ws.checkouts(name, task.as_ref())?
                };
                if self.command == RepoPath {
                    let row = rows.into_iter().next().ok_or(Error::InvalidId)?;
                    if let Some(reason) = row.warning {
                        return Err(RegistrationIssue::Unavailable(reason, row.declared).into());
                    }
                    let path = row.path.ok_or(Error::UnsafePath)?;
                    return Ok(if self.json {
                        out.send(json!(path))
                    } else {
                        format!("{}\n", path.display())
                    });
                }
                Ok(out.repo_list(&rows))
            }
        }
    }
}
