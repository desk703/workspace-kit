//! The eight offline type commands. Text and JSON use the very same Markdown.
use crate::{Language, VERSION};
use serde_json::json;

#[derive(PartialEq)]
pub(super) struct Specification {
    pub id: &'static str,
    en: &'static str,
    zh: &'static str,
}

macro_rules! spec {
    ($id:literal) => {
        Specification {
            id: $id,
            en: include_str!(concat!("../../kit-core/src/", $id, "/spec.md")),
            zh: include_str!(concat!("../../kit-core/src/", $id, "/spec.zh-CN.md")),
        }
    };
}

pub(super) const TYPES: &[Specification] = &[
    spec!("workspace"),
    spec!("context"),
    spec!("domain"),
    spec!("skill"),
    spec!("tool"),
    spec!("task"),
    spec!("repo"),
    spec!("todo"),
];

pub(super) fn commands() -> impl Iterator<Item = String> {
    TYPES.iter().map(|ty| format!("wk {}", ty.id))
}

impl Specification {
    pub fn render(&self, lang: Language, json: bool) -> String {
        let body = lang.text(self.en, self.zh);
        if !json {
            return body.to_owned();
        }
        let title = body
            .lines()
            .next()
            .unwrap_or_default()
            .trim_start_matches("# ");
        format!(
            "{}\n",
            json!({"schemaVersion":2,"version":VERSION,"result":{"id":self.id,"title":title,"body":body}})
        )
    }
}
