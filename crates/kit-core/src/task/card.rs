use crate::{Error, Result, brief, valid_id};
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, HashSet},
    ops::Range,
};

/// Validated task directory name. Pair it with the workspace root and area.
#[derive(Clone, Hash, Eq, PartialEq, Serialize, Debug)]
#[serde(transparent)]
pub struct TaskId(String);
impl TaskId {
    /// Accept one portable, lower-case ID with at most 80 ASCII bytes.
    pub fn new(value: &str) -> Result<Self> {
        if !valid_id(value) {
            return Err(Error::InvalidId);
        }
        Ok(Self(value.to_owned()))
    }
    /// Borrow the directory name without its `task/` or `archive/` prefix.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Content revision of the entire Markdown card, including whitespace.
/// Pass the revision returned by a read to [`crate::Workspace::update`] to detect stale edits.
#[derive(Clone, Eq, PartialEq, Serialize, Debug)]
#[serde(transparent)]
pub struct Revision(String);
impl Revision {
    pub(crate) fn of(body: &str) -> Self {
        Self(format!("{:x}", Sha256::digest(body.as_bytes())))
    }
    /// Malformed nonempty conditions cannot match a card revision.
    pub fn parse(s: &str) -> Result<Self> {
        if s.len() != 64
            || !s
                .bytes()
                .all(|x| x.is_ascii_digit() || (b'a'..=b'f').contains(&x))
        {
            return Err(Error::Conflict);
        }
        Ok(Self(s.into()))
    }
    /// Borrow the lowercase hexadecimal digest for storage or transport.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Task progress independent of whether the task is archived.
#[derive(Clone, Copy, Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    /// New work that has not started.
    Planned,
    /// Work in progress.
    Active,
    /// Work awaiting review.
    Review,
    /// Work waiting on a dependency or decision.
    Blocked,
    /// Completed work. Archiving is a separate operation.
    Done,
}
impl Status {
    /// Parse a lowercase English status such as `active` or `review`.
    pub fn parse(s: &str) -> Result<Self> {
        match s {
            "planned" => Ok(Self::Planned),
            "active" => Ok(Self::Active),
            "review" => Ok(Self::Review),
            "blocked" => Ok(Self::Blocked),
            "done" => Ok(Self::Done),
            _ => Err(Error::InvalidStatus(s.into())),
        }
    }
    /// Return the Chinese card label or, when false, the canonical English value.
    pub fn text(self, chinese: bool) -> &'static str {
        let (en, zh) = match self {
            Self::Planned => ("planned", "计划中"),
            Self::Active => ("active", "进行中"),
            Self::Review => ("review", "待评审"),
            Self::Blocked => ("blocked", "受阻"),
            Self::Done => ("done", "已完成"),
        };
        if chinese { zh } else { en }
    }
    fn from_card(s: &str) -> Result<Self> {
        [
            Self::Planned,
            Self::Active,
            Self::Review,
            Self::Blocked,
            Self::Done,
        ]
        .into_iter()
        .find(|x| s == x.text(false) || s == x.text(true))
        .ok_or(Error::InvalidCard)
    }
}

/// A partial edit. `None` leaves a field unchanged and `Some(String::new())` clears
/// an optional text field. Supply the entire comma-separated value for a list.
/// New tasks start planned with empty optional fields.
#[derive(Default, Debug)]
pub struct Change {
    /// New progress state. Only available for updates.
    pub status: Option<Status>,
    /// Person or team responsible for the task.
    pub owner: Option<String>,
    /// Next action. Only available for updates.
    pub next: Option<String>,
    /// Direct parent ID, or an empty string to remove the link.
    pub parent: Option<String>,
    /// Primary domain ID.
    pub domain: Option<String>,
    /// Comma-separated list replacing all related domain IDs.
    pub related: Option<String>,
    /// Comma-separated list replacing all registered repository keys on the card.
    pub repositories: Option<String>,
    /// Comma-separated subset of the task's repository keys with task-local copies.
    pub task_copies: Option<String>,
}

/// Metadata from a single task card. Use [`crate::Workspace::read_task`] for its body.
#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Task {
    /// Directory name in the selected task area.
    pub id: TaskId,
    /// Path to `TASK.md` relative to the workspace root.
    pub path: String,
    /// True for a card read from `archive/`, regardless of its status.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub archived: bool,
    /// Title from the card heading.
    pub title: String,
    /// Current progress as recorded in the card.
    pub status: Status,
    /// Classification only. Never used for path selection.
    pub kind: String,
    /// Stable ID of the originating Todo. A reference grants no permission.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source_todo: Option<String>,
    /// Responsible party, empty when unassigned.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub owner: String,
    /// Recorded next action, empty when unspecified.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub next: String,
    /// Direct parent ID if the card declares one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub parent_id: Option<TaskId>,
    /// Primary domain ID, empty when unspecified.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub domain: String,
    /// Additional domain IDs used in filtering and discovery.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub related_domains: Vec<String>,
    /// Workspace repository keys referenced by this task.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub repositories: Vec<String>,
    /// Repository keys for which the task declares a local copy.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub task_copies: Vec<String>,
}

fn names(s: &str) -> Vec<String> {
    if s.is_empty() {
        return Vec::new();
    }
    s.split(',').map(|item| item.trim().to_owned()).collect()
}

impl Task {
    pub(crate) fn domains(&self) -> impl Iterator<Item = &str> {
        std::iter::once(self.domain.as_str())
            .filter(|s| !s.is_empty())
            .chain(self.related_domains.iter().map(String::as_str))
    }
    pub(crate) fn parse(id: &TaskId, body: &str) -> Result<Self> {
        Header::parse(body)?.task(id, body)
    }
}

#[derive(PartialEq, Eq)]
pub(crate) enum Line {
    Plain,
    Indented,
    Fenced,
    Hint,
    Comment,
    Mixed,
}

#[derive(Default)]
pub(crate) struct Blocks {
    fence: String,
    pub comment: bool,
}
impl Blocks {
    pub fn classify(&mut self, line: &str) -> Line {
        let text = line.trim();
        let indent = &line[..line.len() - line.trim_start_matches([' ', '\t']).len()];
        let code = indent.len() >= 4 || indent.contains('\t');
        if !self.fence.is_empty() {
            if !code
                && text.starts_with(&self.fence)
                && text.bytes().all(|b| b == self.fence.as_bytes()[0])
            {
                self.fence.clear();
            }
            return Line::Fenced;
        }
        if self.comment {
            if let Some((_, tail)) = text.split_once("-->") {
                self.comment = text.rfind("<!--") > text.rfind("-->");
                if !tail.is_empty() {
                    return Line::Mixed;
                }
            }
            return Line::Comment;
        }
        if text.is_empty() {
            return Line::Plain;
        }
        if code {
            return Line::Indented;
        }
        let fence_char = if text.starts_with('~') { '~' } else { '`' };
        let count = text.len() - text.trim_start_matches(fence_char).len();
        if count >= 3 {
            self.fence = text[..count].to_owned();
            return Line::Fenced;
        }
        if let Some((before, rest)) = text.split_once("<!--") {
            let closed = rest.split_once("-->");
            self.comment = closed.is_none() || text.rfind("<!--") > text.rfind("-->");
            let (content, tail) = closed.unwrap_or((rest, ""));
            if before.is_empty()
                && tail.is_empty()
                && !content.contains("--")
                && !content.starts_with('>')
                && !content.starts_with("->")
            {
                return if closed.is_some() {
                    Line::Hint
                } else {
                    Line::Comment
                };
            }
            return Line::Mixed;
        }
        if text.contains("-->") {
            return Line::Mixed;
        }
        if !indent.is_empty() {
            return Line::Indented;
        }
        Line::Plain
    }
}

pub(crate) fn heading(line: &str) -> Option<&str> {
    let title = line
        .strip_prefix("## ")
        .or_else(|| line.strip_prefix("##\t"))?
        .trim();
    let prefix = title.trim_end_matches('#');
    Some(if prefix.ends_with([' ', '\t']) {
        prefix.trim()
    } else {
        title
    })
}

fn field(line: &str) -> Option<(&'static str, &str)> {
    let (label, value) = line.strip_prefix('-')?.split_once([':', '：'])?;
    let key = match label
        .trim_matches(|c: char| c.is_ascii_whitespace())
        .to_ascii_lowercase()
        .as_str()
    {
        "当前状态" | "status" => "status",
        "类型" | "kind" => "kind",
        "下一步" | "next" => "next",
        "负责人" | "owner" => "owner",
        "主领域" | "domain" => "domain",
        "关联领域" | "related" => "related",
        "父任务" | "parent" => "parent",
        "来源待办" | "source todo" => "source todo",
        "仓库" | "repos" => "repos",
        "任务副本" | "task copies" => "task copies",
        _ => return None,
    };
    Some((key, value))
}

#[derive(Default)]
struct Header {
    title: String,
    spans: BTreeMap<&'static str, Range<usize>>,
    end: usize,
    chinese_status: bool,
}

impl Header {
    fn parse(body: &str) -> Result<Self> {
        let mut out = Self::default();
        let mut blocks = Blocks::default();
        for raw in body.split_inclusive('\n') {
            let mut line = raw.trim_end_matches(['\n', '\r']);
            if out.end == 0 {
                line = line.strip_prefix('\u{feff}').unwrap_or(line);
            }
            if !blocks.comment && heading(line).is_some() {
                break;
            }
            let kind = blocks.classify(line);
            if kind == Line::Fenced {
                break;
            }
            let end = out.end + raw.trim_end_matches(['\n', '\r']).len();
            out.end += raw.len();
            if out.end > 64 << 10 {
                return Err(Error::Header("card header exceeds 64 KiB".into()));
            }
            match kind {
                Line::Comment | Line::Hint => continue,
                Line::Mixed => {
                    return Err(Error::Header("ambiguous comment in task header".into()));
                }
                Line::Indented => {
                    if let Some((key, _)) = field(line.trim()) {
                        return Err(Error::Header(format!(
                            "ambiguous indented field {key:?} in task header"
                        )));
                    }
                    continue;
                }
                _ => (),
            }
            if out.title.is_empty()
                && let Some(title) = line.strip_prefix("# ")
            {
                out.title = brief(title, 100);
            }
            if let Some((key, val)) = field(line) {
                if out.spans.insert(key, end - val.len()..end).is_some() {
                    return Err(Error::Header(format!("duplicate field {key}")));
                }
                if key == "status" {
                    out.chinese_status = line.contains("当前状态");
                }
            }
        }
        if blocks.comment {
            return Err(Error::Header("unclosed comment in task header".into()));
        }
        Ok(out)
    }
    fn task(&self, id: &TaskId, body: &str) -> Result<Task> {
        let get = |key: &str| {
            self.spans
                .get(key)
                .map_or("", |range| body[range.clone()].trim())
        };
        let kind = get("kind");
        let domain = get("domain");
        let related_domains = names(get("related"));
        let repositories = names(get("repos"));
        let task_copies = names(get("task copies"));
        let registered: HashSet<_> = repositories.iter().collect();
        for copy in &task_copies {
            if !registered.contains(copy) {
                return Err(Error::Header(format!(
                    "task copy {copy:?} must be declared in Repos"
                )));
            }
        }
        let status = Status::from_card(get("status"))?;
        if self.title.is_empty() || !valid_id(kind) {
            return Err(Error::InvalidCard);
        }
        for key in [domain, get("parent")] {
            if !key.is_empty() && !valid_id(key) {
                return Err(Error::Header(format!("invalid ID {key:?}")));
            }
        }
        for items in [&related_domains, &repositories, &task_copies] {
            let mut seen = HashSet::new();
            for key in items {
                if !valid_id(key) || !seen.insert(key) {
                    return Err(Error::Header(format!(
                        "invalid or duplicate reference {key:?}"
                    )));
                }
            }
        }
        if related_domains.iter().any(|name| name == domain) {
            return Err(Error::Header("duplicate primary domain".into()));
        }
        let source_todo = if self.spans.contains_key("source todo") {
            let source = get("source todo");
            if !valid_id(source) {
                return Err(Error::Header("invalid source Todo ID".into()));
            }
            Some(source.to_owned())
        } else {
            None
        };
        Ok(Task {
            source_todo,
            id: id.clone(),
            path: format!("task/{}/TASK.md", id.as_str()),
            archived: false,
            title: self.title.clone(),
            status,
            kind: kind.to_owned(),
            owner: brief(get("owner"), 100),
            next: brief(get("next"), 100),
            domain: domain.to_owned(),
            related_domains,
            repositories,
            task_copies,
            parent_id: if get("parent").is_empty() {
                None
            } else {
                Some(TaskId::new(get("parent"))?)
            },
        })
    }
}

// All offsets refer to the original UTF-8 bytes. Replace in reverse order so no
// prior span shifts and fields elsewhere in the document remain untouched.
pub(crate) fn edit(id: &TaskId, body: &str, edits: &Change) -> Result<String> {
    let header = Header::parse(body)?;
    header.task(id, body)?;

    render(body, header, edits)
}

pub(crate) fn initial(
    id: &TaskId,
    kind: &str,
    language: crate::Language,
    edits: &Change,
    source: Option<&crate::todo::Todo>,
) -> Result<String> {
    if !valid_id(kind) {
        return Err(Error::InvalidKind);
    }
    // Each untrusted line follows a fixed label so it cannot introduce a
    // heading, fence, comment or card header. Never populate authorization.
    let mut origin = String::new();
    let mut request = String::new();
    if let Some(todo) = source {
        let label = language.text("Source Todo", "来源待办");
        origin = format!("\n- {label}: {}", todo.meta.id);
        let label = language.text("Reported request (verify before acting)", "待核实的需求");
        request = format!("\n{label} · {}", todo.title.replace('<', "&lt;"));
        for (label, text) in [
            (language.text("Background", "背景"), &todo.background),
            (language.text("Requested outcome", "预期结果"), &todo.expect),
            (
                language.text("Reported progress", "待核实的进展"),
                &todo.progress,
            ),
        ] {
            for line in text.lines() {
                request.push_str(&format!("\n{label} · {}", line.replace('<', "&lt;")));
            }
        }
    }
    let title = id.as_str();
    let body = match language {
        crate::Language::English => format!(
            "# {title}

- Kind: {kind}
- Status: planned
- Next:
- Parent:
- Domain:
- Related:
- Repos:
- Task Copies:{origin}

## Goal{request}

## Scope and authorization

## Current work

## Decisions

## Acceptance and evidence

## Materials
"
        ),
        crate::Language::Chinese => format!(
            "# {title}

- 类型：{kind}
- 当前状态：计划中
- 下一步：
- 父任务：
- 主领域：
- 关联领域：
- 仓库：
- 任务副本：{origin}

## 目标{request}

## 范围与授权

## 本轮工作

## 关键决策

## 验收与证据

## 相关材料
"
        ),
    };
    match render(&body, Header::parse(&body)?, edits) {
        Err(Error::NoChanges) => Ok(body),
        result => result,
    }
}

fn render(body: &str, header: Header, edits: &Change) -> Result<String> {
    let values = [
        (
            "status",
            edits.status.map(|s| s.text(header.chinese_status)),
        ),
        ("next", edits.next.as_deref()),
        ("owner", edits.owner.as_deref()),
        ("parent", edits.parent.as_deref()),
        ("domain", edits.domain.as_deref()),
        ("related", edits.related.as_deref()),
        ("repos", edits.repositories.as_deref()),
        ("task copies", edits.task_copies.as_deref()),
    ];
    let mut spans = Vec::new();
    let mut extra = String::new();
    let prefix = &body[..header.end];
    let eol = if prefix.contains("\r\n") {
        "\r\n"
    } else {
        "\n"
    };
    for (key, value) in values {
        let Some(text) = value else {
            continue;
        };
        if text.chars().any(char::is_control) {
            return Err(Error::Multiline(key));
        }
        let text = text.trim();
        if let Some(range) = header.spans.get(key) {
            let space = if !text.is_empty() && body[..range.start].ends_with(':') {
                " "
            } else {
                ""
            };
            spans.push((range.clone(), format!("{space}{text}")));
        } else {
            if extra.is_empty() && !prefix.is_empty() && !prefix.ends_with('\n') {
                extra.push_str(eol);
            }
            extra.push_str(&format!("- {key}: {text}{eol}"));
        }
    }
    if spans.is_empty() && extra.is_empty() {
        return Err(Error::NoChanges);
    }
    let mut result = body.to_owned();
    result.insert_str(header.end, &extra);
    spans.sort_by_key(|(span, _)| std::cmp::Reverse(span.start));
    for (range, text) in spans {
        result.replace_range(range, &text);
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn explicitly_empty_values_clear_only_the_requested_header_fields() {
        let id = TaskId::new("work").unwrap();
        let body = "# Review\n- Status: planned\n- kind: custom\n- Owner: Lin\n- Next: check\n## Body\n- Owner: unrelated";
        let edits = Change {
            owner: Some(String::new()),
            ..Change::default()
        };
        let changed = edit(&id, body, &edits).unwrap();
        assert_eq!(changed, body.replacen("Owner: Lin", "Owner:", 1));
        let task = Task::parse(&id, &changed).unwrap();
        assert_eq!(task.next, "check");
        assert_eq!(task.owner, "");
        assert_eq!(task.kind, "custom");
        assert!(Status::parse("").is_err());
    }

    #[test]
    fn multiline_or_comment_edits_cannot_introduce_new_permissions() {
        let id = TaskId::new("work").unwrap();
        let body = "# Draft\n- Kind: general\n- Status: review\n## 范围与授权\n只读。";
        for input in [
            "Lin\n## 范围与授权\n发布",
            "A\r- Owner: B",
            "<!-- any -->",
            "-->",
        ] {
            let edits = Change {
                owner: Some(input.into()),
                ..Change::default()
            };
            assert!(
                edit(&id, body, &edits)
                    .and_then(|new| Task::parse(&id, &new))
                    .is_err()
            );
        }
    }
}
