//! The shareable record is an allowlist. No local paths, card text or cache
//! bookkeeping are ever serialized into the Git payload.
use super::{Result, TodoError};
use crate::{Error, Revision, valid_id};
use serde::{Deserialize, Serialize};

pub const LIMIT: usize = 64 << 10;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TodoStatus {
    Open,
    Claimed,
    Linked,
    Done,
    Dismissed,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Metadata {
    pub id: String,
    pub workspace_id: String,
    pub status: TodoStatus,
    #[serde(default)]
    pub version: u64,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub repos: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub owner: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub claim_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub task_ref: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub result: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub evidence: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Todo {
    #[serde(flatten)]
    pub meta: Metadata,
    pub title: String,
    pub expect: String,
}

pub(super) fn unique_id() -> Result<String> {
    let bytes = crate::files::random_bytes::<16>()?;
    Ok(format!("td-{:032x}", u128::from_le_bytes(bytes)))
}

pub(crate) fn line(s: &str) -> bool {
    !s.is_empty() && s == s.trim() && !s.chars().any(char::is_control)
}

impl Todo {
    pub(super) fn new(target: &str, title: &str, expect: &str, repos: Vec<String>) -> Result<Self> {
        let todo = Self {
            meta: Metadata {
                id: unique_id()?,
                workspace_id: target.into(),
                status: TodoStatus::Open,
                version: 0,
                repos,
                owner: None,
                claim_id: None,
                task_ref: None,
                result: None,
                evidence: None,
            },
            title: title.trim().into(),
            expect: expect.trim().into(),
        };
        todo.markdown()?;
        Ok(todo)
    }
    fn validate(&self) -> Result<()> {
        use TodoStatus::*;
        let m = &self.meta;
        let claimed = matches!(m.status, Claimed | Linked | Done);
        let bound = matches!(m.status, Linked | Done);
        let mut repos = std::collections::HashSet::new();
        if !valid_id(&m.id)
            || !valid_id(&m.workspace_id)
            || !line(&self.title)
            || (!self.expect.is_empty() && !line(&self.expect))
            || m.repos.iter().any(|r| !valid_id(r) || !repos.insert(r))
            || m.owner.is_some() != claimed
            || m.claim_id.is_some() != claimed
            || m.task_ref.is_some() != bound
            || m.task_ref.as_deref().is_some_and(|s| !valid_id(s))
            || m.claim_id.as_deref().is_some_and(|s| !valid_id(s))
            || [&m.owner, &m.result, &m.evidence]
                .into_iter()
                .flatten()
                .any(|s| !line(s))
            || (m.evidence.is_some() && m.status != Done)
            || (m.result.is_some() && !matches!(m.status, Done | Dismissed))
            || (m.result.is_none() && m.status == Dismissed)
        {
            return Err(TodoError::Invalid.into());
        }
        Ok(())
    }
    pub fn path(&self) -> String {
        format!("{}/todo/{}.md", self.meta.workspace_id, self.meta.id)
    }
    /// Canonical UTF-8 Markdown, with a YAML header and a single-line expectation.
    pub fn markdown(&self) -> Result<String> {
        self.validate()?;
        let head = serde_yaml_ng::to_string(&self.meta).map_err(|_| TodoError::Invalid)?;
        let body = format!("---\n{head}---\n# {}\n\n{}\n", self.title, self.expect);
        if body.len() > LIMIT {
            return Err(Error::TooLarge);
        }
        Ok(body)
    }
    pub fn parse(text: &str, target: &str, id: &str) -> Result<Self> {
        if text.len() > LIMIT {
            return Err(Error::TooLarge);
        }
        let text = text.replace("\r\n", "\n");
        let (yaml, body) = text
            .strip_prefix("---\n")
            .and_then(|s| s.split_once("\n---\n"))
            .ok_or(TodoError::Invalid)?;
        let meta: Metadata = serde_yaml_ng::from_str(yaml).map_err(|_| TodoError::Invalid)?;
        let mut lines = body.lines();
        let title = lines
            .next()
            .and_then(|l| l.strip_prefix("# "))
            .ok_or(TodoError::Invalid)?;
        let todo = Self {
            meta,
            title: title.into(),
            expect: lines.collect::<Vec<_>>().join("\n").trim().into(),
        };
        if todo.meta.id != id || todo.meta.workspace_id != target {
            return Err(TodoError::Invalid.into());
        }
        todo.markdown()?;
        Ok(todo)
    }
    pub fn revision(&self) -> Result<Revision> {
        Ok(Revision::of(&self.markdown()?))
    }
    pub(super) fn same_source(&self, other: &Self) -> bool {
        self.meta.id == other.meta.id
            && self.meta.workspace_id == other.meta.workspace_id
            && self.title == other.title
            && self.expect == other.expect
            && self.meta.repos == other.meta.repos
    }
}
