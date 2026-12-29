//! Render the same validation in human and JSON v2 form.
use crate::output::Output;
use kit_core::{CheckIssue, LinkState, Validation};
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
            let suggestion = self.suggestion(issue, path);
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
            DuplicateTodo => l(
                "Multiple tasks share a source Todo",
                "多张任务卡关联了同一条待办",
            )
            .into(),
            Routing(e) | Structure(e) | TaskStructure(e) | DiscoveryGuide(e) | Card(e) => {
                self.lang.error(e)
            }
            DiscoveryDirectory(issue) | TaskDirectory(issue) => self.issue(issue, false),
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
            Description | SkillDescription { .. } => {
                l("Missing or invalid description", "简介缺失或无效").into()
            }
            SkillMetadata => l(
                "Invalid skill metadata or oversized header",
                "技能元数据无效或文件头过大",
            )
            .into(),
            AmbiguousSkill => l("Duplicate normalized skill ID", "技能 ID 归一化后同名").into(),
            SkillName => l(
                "Missing, invalid or mismatched skill name",
                "技能名称缺失、无效或与目录 ID 不一致",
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
    fn suggestion(&self, issue: &CheckIssue, path: &str) -> String {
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
            Ignore => return format!("{}/{path}", l("Review .gitignore and add ", "核对 .gitignore 并加入 ")),
            DuplicateTodo=>l("Check both task areas and keep one binding per Todo.","核对活动区和归档区，每条待办保留一个任务绑定。"),
            Routing(_)=>l("Check the workspace ID, topics and ownership declarations.","核对工作区 ID、主题和负责的仓库。"),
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
            Description => {
                let bytes = kit_core::AGENTS_HEADER_BYTES;
                return if self.lang.chinese() {
                    format!("在文件开头 {bytes} 字节内的两行 --- 之间写入单行 description: 简介。")
                } else {
                    format!("Add a single description: line between opening and closing --- within the first {bytes} bytes.")
                };
            }
            SkillDescription { max_chars } => {
                return if self.lang.chinese() {
                    format!("请填写非空 YAML 简介，最多 {max_chars} 字符。")
                } else {
                    format!("Supply a nonblank YAML description of at most {max_chars} characters.")
                };
            }
            SkillMetadata => l(
                "Check YAML delimiters, supported fields, types and limits with wk skill.",
                "用 wk skill 核对 YAML 边界、支持的字段、类型和长度限制。",
            ),
            AmbiguousSkill => l(
                "Compare original paths and references before selecting or renaming either package.",
                "先核对各包原始路径和引用，再决定如何选用或改名。",
            ),
            SkillName => l(
                "Verify the intended name and directory ID, then update references.",
                "核对技能名称和目录 ID，改名后同步引用。",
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
        }.to_owned()
    }
}
