//! Render the same validation in human and JSON v2 form.
use crate::output::Output;
use kit_core::{CheckIssue, Error, LinkState, TemplateIssue, Validation};
use serde_json::json;
use std::fmt::Write;

impl Output<'_> {
    pub(super) fn validation(&self, report: &Validation) -> String {
        let mut text = String::new();
        let mut findings = Vec::new();
        for finding in &report.findings {
            let issue = &finding.issue;
            let level = if issue.is_warning() {
                "warning"
            } else {
                "error"
            };
            let code = issue.code();
            let path = &finding.path;
            let message = self.check_message(issue, path);
            let suggestion = if matches!(issue, CheckIssue::Ignore) {
                format!("{}/{path}", self.suggestion(issue))
            } else {
                self.suggestion(issue).to_owned()
            };
            if self.json {
                findings.push(json!({"level":level,"code":code,"path":path,"message":message,"suggestion":suggestion}));
            } else {
                let _ = writeln!(text, "{level} {code} {path} {message}\n   {suggestion}");
            }
        }
        if self.json {
            self.send(json!({"ok":report.ok(),"findings":findings}))
        } else if text.is_empty() {
            "OK\n".into()
        } else {
            text
        }
    }

    fn check_message(&self, issue: &CheckIssue, path: &str) -> String {
        use CheckIssue::*;
        let l = |en, zh| self.lang.text(en, zh);
        match issue {
            Template(e) if self.lang.chinese() => self.template_finding(e),
            Structure(e) | TaskStructure(e) | DiscoveryGuide(e) | Card(e) | Template(e) => {
                self.lang.error(e)
            }
            DiscoveryDirectory(issue) | TaskDirectory(issue) | TemplateDirectory(issue) => {
                self.issue(issue, false)
            }
            Repository(w) => self.repository_diagnostic(Some(w), path),
            Git => l(
                "Cannot inspect the local Git index",
                "无法核验本机 Git 索引",
            )
            .into(),
            GitRegistration => l("Unverified worktree marker", "工作树登记未通过验证").into(),
            NoGit => l(
                "No Git worktree found. Local isolation not checked.",
                "没有找到 Git 工作树，未检查本机数据隔离。",
            )
            .into(),
            GitExcluded => l(
                "Local isolation not checked because .git is excluded",
                ".git 已排除，未检查本机数据隔离",
            )
            .into(),
            Tracked => l("Git tracks local data", "Git 已跟踪本机数据").into(),
            Ignore => l("Local path is not ignored", "本机路径未被忽略").into(),
            Checkout(warning) => self.repository_diagnostic(Some(warning), ""),
            Duplicate(id) => format!("duplicate task ID {:?}", id.as_str()),
            Reference(reason) => reason.to_string(),
            EmptyGuide => l("Empty guide", "指引为空").into(),
            UnknownDomain => l("Invalid domain prefix or name", "领域前缀或名称无效").into(),
            Description => l("Missing or invalid description", "简介缺失或无效").into(),
            SkillName => l(
                "Skill name differs from its directory ID",
                "技能名称与目录 ID 不一致",
            )
            .into(),
            Material => l(
                "Check material reference in TASK.md",
                "请核对任务卡中的材料引用",
            )
            .into(),
            UnregisteredRepository(key) => format!("unregistered repo {key:?}"),
            UnregisteredLink(key) => format!("unregistered link {key:?}"),
            Link(state) => match state {
                LinkState::Verified => "verified",
                LinkState::Unavailable => "unavailable",
                LinkState::Mismatch => "mismatch",
            }
            .into(),
        }
    }

    // v2 reports localize layout messages and suggestions but preserve
    // the underlying parser diagnostic for invalid source data.
    fn template_finding(&self, error: &Error) -> String {
        use TemplateIssue::*;
        match error {
            Error::Template(ExpectedDirectory(path)) => {
                format!("任务目录位置不能写入普通文件：{path}")
            }
            Error::Template(CheckoutFile(path)) => format!("工作副本位置不能写入普通文件：{path}"),
            Error::Template(CheckoutDirectory(path)) => {
                format!("工作副本目录未声明，请检查任务副本字段：{path}")
            }
            Error::Template(Collision(path)) => format!("文件和目录同名：{path}"),
            Error::Template(Entry(_) | Directory(_) | Planned(_) | Mismatch(_) | Total)
            | Error::Reference(_)
            | Error::Header(_) => error.to_string(),
            Error::At { source, .. } if matches!(source.as_ref(), Error::Template(Encoding)) => {
                error.to_string()
            }
            _ => self.lang.error(error),
        }
    }

    fn suggestion(&self, issue: &CheckIssue) -> &'static str {
        use CheckIssue::*;
        let l = |en, zh| self.lang.text(en, zh);
        match issue {
            Repository(_) => l(
                "Verify the checkout, Git identity and local mapping.",
                "核对检出目录、Git 身份和本机映射。",
            ),
            Git | GitRegistration => l(
                "Verify the Git worktree and index, then rerun wk check --git.",
                "核对 Git 工作树和索引后重新运行 wk check --git。",
            ),
            GitExcluded | NoGit => l(
                "Verify local isolation in an authorized Git worktree.",
                "请在获准检查的 Git 工作树中核对本机数据隔离。",
            ),
            Tracked => l(
                "Review the index privately. Obtain approval before untracking files and keep local copies.",
                "私下核对索引，取得授权后再取消跟踪，保留本机副本。",
            ),
            Ignore => l("Review .gitignore and add ", "核对 .gitignore 并加入 "),
            Structure(_) => l(
                "Restore the required file or directory at this path.",
                "核对路径并恢复所需文件或目录。",
            ),
            EmptyGuide => l(
                "Explain where to start and when to confirm permission.",
                "说明从哪里开始以及何时需要确认授权。",
            ),
            DiscoveryDirectory(_) => l(
                "Check directory IDs and replace links with real directories.",
                "核对目录 ID，入口目录不能是链接。",
            ),
            DiscoveryGuide(_) => l(
                "Provide a regular guide file at this path.",
                "在此路径提供普通入口文件。",
            ),
            UnknownDomain => l(
                "Use <existing-domain>-<name>, common-<name> or a single word. Update references after renaming.",
                "请使用已有领域-名称、common-名称或单个词，改名后同步引用。",
            ),
            Description => l(
                "Add a single description: line between opening and closing --- within the first 4 KiB.",
                "在文件开头 4 KiB 内的两行 --- 之间写入单行 description: 简介。",
            ),
            SkillName => l(
                "Verify the intended name and directory ID, then update references.",
                "核对技能名称和目录 ID，改名后同步引用。",
            ),
            TemplateDirectory(_) | Template(_) => l(
                "Check the task header, output paths and exclusions.",
                "核对任务卡头、模板输出路径及排除规则。",
            ),
            TaskDirectory(_) | TaskStructure(_) | Duplicate(_) | Checkout(_) => l(
                "Check task IDs, guides and directory layout.",
                "核对任务 ID、入口和目录结构。",
            ),
            Card(_) => l(
                "Check the task header and required fields.",
                "核对任务卡头和必需字段。",
            ),
            Reference(_) => l(
                "Verify parent, domain and repository references against this workspace.",
                "核对当前工作区内的父任务、领域和仓库引用。",
            ),
            Material => l(
                "Correct the link or confirm this is a planned deliverable.",
                "修正链接或确认这是计划中的交付物。",
            ),
            UnregisteredRepository(_) | UnregisteredLink(_) => l(
                "Match local mapping keys to registered repositories and links.",
                "核对本机映射键和已登记的仓库及关联工作区。",
            ),
            Link(_) => l(
                "Verify the linked path and workspace ID.",
                "核对关联路径和工作区 ID。",
            ),
        }
    }
}
