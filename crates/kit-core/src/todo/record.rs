//! One Markdown file per Todo in the workspace root’s todo directory.
use super::{Result, TodoError};
use crate::{Language, valid_id};
use serde::{Deserialize, Serialize};
use std::fmt::Write;

pub const LIMIT: usize = 64 << 10;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TodoStatus {
    Open,
    InProgress,
    Done,
    Dismissed,
}

impl TodoStatus {
    pub fn archived(self) -> bool {
        matches!(self, Self::Done | Self::Dismissed)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Metadata {
    pub id: String,
    pub workspace_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_workspace_id: Option<String>,
    pub status: TodoStatus,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub repos: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Todo {
    #[serde(flatten)]
    pub meta: Metadata,
    pub title: String,
    pub background: String,
    pub expect: String,
    pub progress: String,
    pub result: String,
}

const SECTIONS: [(&str, &str); 4] = [
    ("Background", "背景"),
    ("Expected outcome", "预期"),
    ("Progress", "进展"),
    ("Result", "结果"),
];

impl Todo {
    pub(super) fn new(
        source: &str,
        target: &str,
        title: &str,
        background: &str,
        expect: &str,
        repos: Vec<String>,
    ) -> Result<Self> {
        let bytes = crate::files::random_bytes::<16>()?;
        let todo = Self {
            meta: Metadata {
                id: format!("td-{:032x}", u128::from_le_bytes(bytes)),
                workspace_id: target.into(),
                source_workspace_id: (source != target).then(|| source.to_owned()),
                status: TodoStatus::Open,
                repos,
            },
            title: title.trim().into(),
            background: background.trim().into(),
            expect: expect.trim().into(),
            progress: String::new(),
            result: String::new(),
        };
        todo.validate()?;
        Ok(todo)
    }

    pub fn path(&self) -> String {
        format!("todo/{}.md", self.meta.id)
    }

    pub(super) fn validate(&self) -> Result<()> {
        self.markdown(Language::English).map(|_| ())
    }

    pub fn markdown(&self, lang: Language) -> Result<String> {
        let m = &self.meta;
        let mut repos = std::collections::HashSet::new();
        if !valid_id(&m.id)
            || !valid_id(&m.workspace_id)
            || m.source_workspace_id
                .as_deref()
                .is_some_and(|id| !valid_id(id))
            || m.repos.iter().any(|r| !valid_id(r) || !repos.insert(r))
            || self.title.is_empty()
            || self.title.trim() != self.title
            || self.title.chars().any(char::is_control)
        {
            return Err(TodoError::Invalid.into());
        }
        let header = serde_yaml_ng::to_string(m).map_err(|_| TodoError::Invalid)?;
        let mut content = format!("---\n{header}---\n# {}\n", self.title);
        let values = [&self.background, &self.expect, &self.progress, &self.result];
        for ((en, zh), value) in SECTIONS.into_iter().zip(values) {
            if value.lines().any(|line| line.starts_with("## "))
                || value
                    .chars()
                    .any(|c| c.is_control() && !matches!(c, '\n' | '\t'))
            {
                return Err(TodoError::Invalid.into());
            }
            writeln!(content, "\n## {}", lang.text(en, zh)).unwrap();
            if !value.is_empty() {
                writeln!(content, "\n{value}").unwrap();
            }
        }
        if content.len() > LIMIT {
            return Err(TodoError::Size.into());
        }
        Ok(content)
    }

    pub fn parse(text: &str, id: &str) -> Result<Self> {
        Self::document(text, id).map(|(todo, _)| todo)
    }

    // Editing with a different interface language keeps the original headings.
    pub(super) fn document(text: &str, id: &str) -> Result<(Self, Language)> {
        if text.len() > LIMIT {
            return Err(TodoError::Size.into());
        }
        let text = text.replace("\r\n", "\n");
        let (yaml, body) = text
            .strip_prefix("---\n")
            .and_then(|s| s.split_once("\n---\n"))
            .ok_or(TodoError::Invalid)?;
        let meta: Metadata = serde_yaml_ng::from_str(yaml).map_err(|_| TodoError::Invalid)?;
        if meta.id != id {
            return Err(TodoError::Invalid.into());
        }
        let mut parts = body.split("\n## ");
        let title = parts
            .next()
            .and_then(|s| s.strip_prefix("# "))
            .ok_or(TodoError::Invalid)?
            .trim()
            .to_owned();
        let mut sections = [None; 4];
        let mut language = None;
        for part in parts {
            let (name, value) = part.split_once('\n').unwrap_or((part, ""));
            let index = SECTIONS
                .iter()
                .position(|&(en, zh)| name == en || name == zh)
                .ok_or(TodoError::Invalid)?;
            language.get_or_insert(if name == SECTIONS[index].1 {
                Language::Chinese
            } else {
                Language::English
            });
            if sections[index].replace(value.trim()).is_some() {
                return Err(TodoError::Invalid.into());
            }
        }
        let [background, expect, progress, result] =
            sections.map(|item| item.unwrap_or_default().to_owned());
        let todo = Self {
            meta,
            title,
            background,
            expect,
            progress,
            result,
        };
        todo.validate()?;
        Ok((todo, language.unwrap_or_default()))
    }
}
