//! Render query results only after the Core has selected visible data.
use crate::output::Output;
use kit_core::{
    Capability, Inventory, Issue, LinkState, LinkedWorkspace, ReferenceIssue, Repository,
    RepositoryWarning, Search, View, WorkspaceTree,
};
use serde_json::{Value, json};

impl Output<'_> {
    pub(crate) fn commands(&self, view: &View) -> Vec<String> {
        let mut commands: Vec<String> = match view.scope {
            "task" => [
                "wk task show",
                "wk task show --handoff",
                "wk task update --help",
                "wk check",
                "wk check list",
            ]
            .map(String::from)
            .into(),
            "archive" => ["wk task list --archived", "wk task restore --help"]
                .map(String::from)
                .into(),
            _ => [
                "wk task list",
                "wk repo list",
                "wk workspace list",
                "wk check",
                "wk check list",
            ]
            .map(String::from)
            .into(),
        };
        if view.scope == "domain"
            && let Some(id) = self.ws.location().split('/').nth(1)
        {
            commands[0] = format!("wk task list --domain {id}");
        }
        if !view.repositories.is_empty()
            && let Some((detail, _)) = &view.task
        {
            commands.push(format!("wk repo status --task {}", detail.task.id.as_str()));
        }
        if matches!(view.scope, "task" | "domain" | "domains" | "workspace") {
            commands.push("wk find".into());
        }
        if self.json {
            commands.extend(crate::spec::commands());
        }
        commands
    }

    pub(super) fn issue(&self, issue: &Issue, find: bool) -> String {
        let l = |en, zh| self.lang.text(en, zh);
        let prefix = |path: &str| {
            if find {
                format!("{path} ")
            } else {
                String::new()
            }
        };
        match issue {
            Issue::InvalidDirectoryId { base, id } => {
                format!("{}invalid directory ID {id:?}", prefix(base))
            }
            Issue::UnexpectedLink { base, path } => {
                format!("{}unexpected link {path}", prefix(base))
            }
            Issue::Access { path, error } => prefix(path) + &self.lang.error(error),
            Issue::AmbiguousSkill(path) => format!(
                "{path} {}",
                l(
                    "Ambiguous normalized skill ID. Verify the original path.",
                    "技能 ID 归一化后同名，请核对原始路径。"
                )
            ),
            Issue::UnknownDomain(path) => format!(
                "{path} {}",
                l("Invalid domain prefix or name", "领域前缀或名称无效")
            ),
            Issue::Duplicate { id, other } => {
                format!("duplicate task ID {:?} at {other}", id.as_str())
            }
            Issue::Reference { path, reason } => {
                use ReferenceIssue::*;
                let message = match reason {
                    Protected | ProtectedDomain => l(
                        "path excluded by workspace policy",
                        "路径受工作区排除规则保护",
                    )
                    .to_string(),
                    UnknownRepo(id) => format!("unknown repo {id:?}"),
                    Domain { domain, error } => format!("domain {domain}: {error}"),
                    Cycle(id) => format!("parent cycle at {}", id.as_str()),
                    Parent { id, error } => {
                        format!("missing or invalid parent {:?}: {error}", id.as_str())
                    }
                };
                format!("{path}: {message}")
            }
        }
    }

    fn report(
        &self,
        items: Value,
        warnings: Vec<String>,
        counts: Option<(usize, usize)>,
    ) -> String {
        let mut response = self.envelope(items);
        if !warnings.is_empty() {
            response["incomplete"] = json!(true);
            response["warnings"] = json!(warnings);
            if let Some((valid, invalid)) = counts {
                response["validCount"] = json!(valid);
                response["invalidCount"] = json!(invalid);
            }
        }
        format!("{response}\n")
    }

    fn lines(
        &self,
        mut lines: Vec<String>,
        warnings: Vec<String>,
        counts: Option<(usize, usize)>,
    ) -> String {
        let l = |en, zh| self.lang.text(en, zh);
        if !warnings.is_empty() {
            let mut heading = l("Incomplete list", "清单不完整").to_owned();
            if let Some((valid, invalid)) = counts {
                heading.push_str(&format!(
                    " {valid} {} {invalid} {}",
                    l("valid", "有效"),
                    l("invalid", "异常")
                ));
            }
            lines.push(heading);
            lines.extend(warnings.into_iter().map(|w| format!("! {w}")));
        }
        if lines.is_empty() {
            lines.push(l("No entries", "暂无条目").into());
        }
        format!("{}\n", lines.join("\n"))
    }

    pub(crate) fn inventory(&self, list: Inventory) -> String {
        let mut warnings = Vec::new();
        if list.protected {
            warnings.push(
                self.lang
                    .text("Excluded entries skipped", "已跳过受保护条目")
                    .into(),
            );
        }
        warnings.extend(list.issues.iter().map(|issue| self.issue(issue, false)));
        let counts = Some((list.valid_count, list.invalid_count()));
        if self.json {
            return self.report(json!(list.tasks), warnings, counts);
        }
        self.lines(
            list.tasks
                .iter()
                .flat_map(|t| self.task_header(t))
                .collect(),
            warnings,
            counts,
        )
    }

    pub(crate) fn capability(&self, c: &Capability) -> String {
        let group = if c.kind == "domain" {
            String::new()
        } else {
            let domain = if c.domain.is_empty() {
                self.lang.text("shared", "公共")
            } else {
                &c.domain
            };
            format!("[{domain}] ")
        };
        format!("{} {} {group}{} {}", c.kind, c.id, c.description, c.path)
    }

    pub(crate) fn find(&self, search: Search) -> String {
        let warnings = search
            .issues
            .iter()
            .map(|issue| self.issue(issue, true))
            .collect();
        if self.json {
            return self.report(json!(search.items), warnings, None);
        }
        self.lines(
            search.items.iter().map(|c| self.capability(c)).collect(),
            warnings,
            None,
        )
    }

    pub(crate) fn tree(&self, root: &WorkspaceTree) -> String {
        if self.json {
            return self.send(json!(root));
        }
        let mut text = String::new();
        self.render_tree(root, "", "", &mut text);
        text
    }

    fn render_tree(&self, node: &WorkspaceTree, indent: &str, branch: &str, text: &mut String) {
        use std::fmt::Write;
        let l = |en, zh| self.lang.text(en, zh);
        write!(text, "{indent}{branch}{}", node.id).unwrap();
        for label in [&node.name, &node.description] {
            if !label.is_empty() && label != &node.id {
                write!(text, " · {label}").unwrap();
            }
        }
        text.push_str(match node.state {
            LinkState::Mismatch => l(" [ID mismatch]", " [身份不符]"),
            LinkState::Unavailable => l(" [unavailable]", " [不可用]"),
            LinkState::Verified if node.repeated => l(" [seen]", " [已展示]"),
            LinkState::Verified if node.truncated => l(" [truncated]", " [已截断]"),
            LinkState::Verified => "",
        });
        text.push('\n');
        let next = match branch {
            "├── " => "│   ",
            "└── " => "    ",
            _ => "",
        };
        let pad = format!("{indent}{next}");
        let mut remaining = node.children.len() + node.repositories.len();
        let mut edge = || {
            remaining -= 1;
            if remaining == 0 {
                "└── "
            } else {
                "├── "
            }
        };
        for child in &node.children {
            self.render_tree(child, &pad, edge(), text);
        }
        for (key, repo) in &node.repositories {
            writeln!(text, "{pad}{}[repo] {key} · {repo}", edge()).unwrap();
        }
    }

    pub(crate) fn links(&self, links: Vec<LinkedWorkspace>) -> String {
        if self.json {
            return self.send(json!(links));
        }
        let lines = links
            .iter()
            .map(|entry| {
                let state = match entry.state {
                    LinkState::Verified => self.lang.text("verified", "已核验"),
                    LinkState::Mismatch => self.lang.text("mismatch", "身份不符"),
                    LinkState::Unavailable => self.lang.text("unavailable", "不可用"),
                };
                format!(
                    "{} {} {} {state}",
                    entry.name,
                    entry.id,
                    entry.path.as_deref().and_then(|p| p.to_str()).unwrap_or("")
                )
            })
            .collect();
        self.lines(lines, Vec::new(), None)
    }

    fn repo_warning(&self, row: &Repository) -> String {
        self.repository_diagnostic(row.warning.as_ref(), &row.declared)
    }

    pub(super) fn repository_diagnostic(
        &self,
        warning: Option<&RepositoryWarning>,
        declared: &str,
    ) -> String {
        repo_reason(self.lang, warning, declared)
    }
    pub(crate) fn pairs<'b>(&self, pairs: impl Iterator<Item = (&'b str, &'b str)>) -> String {
        if self.json {
            self.send(json!(pairs.collect::<std::collections::BTreeMap<_, _>>()))
        } else {
            self.lines(
                pairs.map(|(k, v)| format!("{k} {v}")).collect(),
                vec![],
                None,
            )
        }
    }
    pub(crate) fn repo_list(&self, rows: &[Repository]) -> String {
        if self.json {
            self.send(json!(
                rows.iter().map(|r| self.repo_json(r)).collect::<Vec<_>>()
            ))
        } else {
            self.lines(
                rows.iter().map(|r| self.repo_line(r)).collect(),
                vec![],
                None,
            )
        }
    }

    fn repo_state(&self, row: &Repository, localize: bool) -> &'static str {
        let (en, zh) = if row.warning.is_some() {
            ("unavailable", "不可用")
        } else if let Some(status) = &row.status {
            if status.modified {
                ("modified", "有改动")
            } else {
                ("clean", "无改动")
            }
        } else {
            ("unverified", "未核验")
        };
        if localize { self.lang.text(en, zh) } else { en }
    }
    pub(crate) fn repo_json(&self, row: &Repository) -> Value {
        let mut v = json!({"id":row.id,"name":row.name,"declared":row.declared,"mapped":row.mapped,
            "path":row.path.as_deref().and_then(|p|p.to_str()).unwrap_or(""),
            "state":self.repo_state(row,false)});
        if let Some(status) = &row.status {
            for (key, value) in [
                ("branch", &status.branch),
                ("commit", &status.commit),
                ("upstream", &status.upstream),
                ("difference", &status.difference),
            ] {
                if !value.is_empty() {
                    v[key] = json!(value);
                }
            }
        }
        if let Some(expected) = &row.expected {
            v["expected"] = json!(expected);
            v["comparison"] = json!(row.comparison());
        }
        if row.task_copy {
            v["taskCopy"] = json!(true);
        }
        if row.warning.is_some() {
            v["warning"] = json!(self.repo_warning(row));
        }
        v
    }
    pub(crate) fn repo_line(&self, row: &Repository) -> String {
        let state = self.repo_state(row, true);
        let empty = kit_core::GitStatus::default();
        let status = row.status.as_ref().unwrap_or(&empty);
        let mut line = format!(
            "{} {} {} {state} {} {} {} {} {}",
            row.name,
            row.id,
            row.path.as_deref().and_then(|p| p.to_str()).unwrap_or(""),
            status.branch,
            status.commit,
            status.upstream,
            status.difference,
            self.repo_warning(row)
        );
        if let Some(expected) = &row.expected
            && let Some(comparison) = row.comparison()
        {
            use kit_core::VersionComparison::*;
            let (en, zh) = match comparison {
                Matched => ("matched", "一致"),
                Different => ("different", "不同"),
                Modified => ("modified", "有改动"),
                Missing => ("missing", "缺失"),
                Unavailable => ("unavailable", "不可用"),
            };
            line.push_str(&format!(
                "  {} {} ({})",
                self.lang.text("Expected", "预期"),
                expected.commit,
                self.lang.text(en, zh)
            ));
        }
        line
    }
}
pub(super) fn repo_reason(
    lang: crate::Language,
    warning: Option<&RepositoryWarning>,
    declared: &str,
) -> String {
    use RepositoryWarning::*;
    let l = |en, zh| lang.text(en, zh);
    match warning {
        Some(Excluded) => l(
            "path excluded by workspace policy",
            "路径受工作区排除规则保护",
        )
        .into(),
        Some(Ambiguous) => l(
            "ambiguous checkout: unexpected repo/ directory",
            "存在非标准 repo/ 目录，无法确定工作副本",
        )
        .into(),
        Some(UnexpectedEntry(path)) if lang.chinese() => {
            format!("工作副本目录中存在未确认的条目 {path}，请核对任务副本字段")
        }
        Some(UnexpectedEntry(path)) => {
            format!("unexpected checkout entry at {path}. Check Task Copies")
        }
        Some(MissingCopy) => format!(
            "{} {}",
            l("required task copy missing:", "缺少任务副本"),
            declared
        ),
        Some(MissingGit) => format!(
            "{} {}",
            l("required task copy lacks .git:", "任务副本缺少 .git"),
            declared
        ),
        Some(InvalidMapping) => {
            "shared repository mapping cannot target workspace root, tasks or archive".into()
        }
        Some(Symlink) => "mapped paths cannot contain symbolic links".into(),
        Some(NotDirectory(path)) if lang.chinese() => {
            format!("{path}：需要真实目录，请勿使用链接或文件")
        }
        Some(NotDirectory(path)) => format!("{path}: expected a directory, not a link or file"),
        Some(MissingCheckout) => l("missing checkout or .git", "缺少检出目录或 .git").into(),
        Some(Registration) => l(
            "worktree registration does not point back to this checkout",
            "工作树登记未指向当前副本",
        )
        .into(),
        Some(Root) => l("unexpected Git root", "Git 根目录与声明不一致").into(),
        Some(Origin) => l(
            "origin missing or different from declared identity",
            "缺少 origin 或与声明的仓库不一致",
        )
        .into(),
        Some(Status) => l("git status failed", "git status 执行失败").into(),
        Some(Inaccessible) => l("cannot read checkout", "无法读取检出目录").into(),
        None => String::new(),
    }
}
