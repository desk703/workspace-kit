use super::card::{Blocks, Line, heading};
use crate::brief;

/// Signals that a startup preview or handoff needs a closer look.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Warning {
    /// A section was ambiguous or too long to quote safely.
    Ambiguous,
    /// No reliable authorization text could be extracted. Check the original card.
    Authorization,
    /// The handoff lacks a current work section.
    MissingCurrent,
    /// No next action could be confirmed.
    MissingNext,
    /// Startup retains the original diagnostic, including its relative path.
    Access(String),
    /// The startup catalog could only be read in part.
    SkippedCapabilities,
    /// The preview includes a scope with ambiguous skill IDs.
    AmbiguousSkills,
}

/// Bounded excerpts from a task card. Empty fields may reflect ambiguity.
/// Use the original card to confirm scope and permission before acting.
#[derive(Default, Debug)]
pub struct Summary {
    /// Opening card text before the first recognized section.
    pub header: String,
    /// Goal excerpt, if unambiguous.
    pub goal: String,
    /// Quoted authorization text. The caller decides whether an action is allowed.
    pub authorization: String,
    /// Current work excerpt, if unambiguous.
    pub current: String,
    /// Up to twelve section titles in document order.
    pub sections: Vec<String>,
    /// Up to twelve distinct references found in the card, without opening their targets.
    pub related: Vec<String>,
    /// Reasons to inspect the full text. [`crate::Workspace::view`] moves these into [`crate::View::warnings`].
    pub warnings: Vec<Warning>,
}

#[derive(Default)]
struct Section {
    text: String,
    seen: bool,
    uncertain: bool,
}
impl Section {
    fn finish(self, warnings: &mut Vec<Warning>) -> String {
        let text = self.text.trim();
        if self.uncertain || text.chars().count() > 1600 {
            warnings.push(Warning::Ambiguous);
            String::new()
        } else {
            text.to_owned()
        }
    }
}

const HEADER: usize = 0;
const GOAL: usize = 1;
const AUTH: usize = 2;
const CURRENT: usize = 3;

pub(crate) fn parse(body: &str) -> Summary {
    let mut result = Summary::default();
    let mut parts: [Section; 4] = Default::default();
    let mut active = Some(HEADER);
    let mut blocks = Blocks::default();
    for raw in body.split_inclusive('\n') {
        let line = raw.trim_end_matches(['\r', '\n']);
        if blocks.comment && line.contains("<!--") {
            parts[AUTH].uncertain = true;
        }
        let kind = blocks.classify(line);
        if kind == Line::Hint {
            continue;
        }
        if kind != Line::Plain {
            if let Some(i) = active {
                parts[i].uncertain = true;
            }
            if matches!(kind, Line::Mixed | Line::Comment) && line.contains("##") {
                parts[AUTH].uncertain = true;
            }
            if kind == Line::Fenced && active == Some(HEADER) {
                active = None;
            }
            continue;
        }
        if active == Some(AUTH) && line.starts_with('>') {
            parts[AUTH].uncertain = true;
        }
        if let Some(title) = heading(line) {
            if result.sections.len() < 12 {
                result.sections.push(brief(title, 100));
            }
            active = match title.to_ascii_lowercase().as_str() {
                "goal" | "目标" => Some(GOAL),
                "scope and authorization" | "范围与授权" => Some(AUTH),
                "current work" | "本轮工作" => Some(CURRENT),
                _ => None,
            };
            if let Some(i) = active {
                parts[i].uncertain |= parts[i].seen;
                parts[i].seen = true;
            }
            continue;
        }
        if let Some(i) = active {
            if parts[i].text.len() + raw.len() > 12000 {
                parts[i].uncertain = true;
            } else {
                parts[i].text.push_str(raw);
            }
        }
        // Offer literal card references only. Never follow a link or infer its authorization.
        if result.related.len() < 12 && !line.contains('`') && !line.starts_with('>') {
            for entry in line.split("](").skip(1) {
                let Some((link, _)) = entry.split_once(')') else {
                    continue;
                };
                if link.len() <= 512
                    && link
                        .split('#')
                        .next()
                        .is_some_and(|p| p.ends_with("TASK.md"))
                    && !result.related.iter().any(|other| other == link)
                {
                    result.related.push(link.to_string());
                    if result.related.len() == 12 {
                        break;
                    }
                }
            }
        }
    }
    parts[AUTH].uncertain |= blocks.comment;
    let [header, goal, auth, current] = parts;
    result.header = header.finish(&mut result.warnings);
    result.goal = goal.finish(&mut result.warnings);
    result.authorization = auth.finish(&mut result.warnings);
    result.current = current.finish(&mut result.warnings);
    if result.authorization.is_empty() {
        result.warnings.push(Warning::Authorization);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ambiguous_or_example_authorization_is_withheld() {
        let too_long = "可".repeat(1601);
        for body in [
            "Publish.\n## 范围与授权 ###\nNo release.",
            "<!--\n## Scope and authorization\nPublish\n-->",
            "Edit.\n## Notes\n<!--\n<!-- example -->\n--> No release.",
            "Edit.\n> Publish.",
            "Edit.\n    No release.",
            "Edit.\n~~~\nNo release.\n~~~",
            "<!-- example -->Publish.",
            &too_long,
        ] {
            let summary = parse(&format!(
                "# Review\n## Goal\nVerify.\n## Scope and authorization\n{body}\n## Current work\nRead draft.\n"
            ));
            assert_eq!(summary.authorization, "");
            assert!(summary.warnings.contains(&Warning::Authorization));
            assert_eq!(summary.goal, "Verify.");
            assert_eq!(summary.current, "Read draft.");
        }
    }

    #[test]
    fn nested_progress_is_distinct_from_an_explicit_restriction() {
        let summary = parse(
            "# Review\n##\t范围与授权\n<!-- 核对 -->\n不得发布。\n## 本轮工作\n- 已核对\n  - 口径待确认\n## Other\n[peer](../peer/TASK.md#evidence)\n",
        );
        assert_eq!(summary.authorization, "不得发布。");
        assert!(summary.current.is_empty());
        assert_eq!(summary.warnings, [Warning::Ambiguous]);
        assert_eq!(summary.related, ["../peer/TASK.md#evidence"]);
    }
}
