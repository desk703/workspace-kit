//! Default offline validation. Keep causes typed until a client renders them.
use crate::{
    Directory, Error, Issue, LinkState, ReferenceIssue, RepositoryWarning, Result, TaskId,
    TemplateLanguage, Workspace,
};
use std::collections::{HashMap, HashSet};

mod materials;

/// A completed inspection. An unsuccessful report is still a usable result.
#[derive(Debug, Default)]
pub struct Validation {
    /// All visible warnings and errors. Use [`Self::ok`] to test for blocking issues.
    pub findings: Vec<Finding>,
}

/// A location and typed diagnostic from a completed workspace check.
#[derive(Debug)]
pub struct Finding {
    /// Workspace-relative path or registered link key.
    pub path: String,
    /// Reason and severity for this finding.
    pub issue: CheckIssue,
}

/// The path on a finding is relative to the workspace, or a registered link
/// key. An inaccessible reference never supplies the target's contents.
#[derive(Debug)]
pub enum CheckIssue {
    /// A required workspace entry could not be verified.
    Structure(Error),
    /// A guidance file is empty.
    EmptyGuide,
    /// A capability directory could not be enumerated cleanly.
    DiscoveryDirectory(Issue),
    /// A capability guide could not be read.
    DiscoveryGuide(Error),
    /// A capability names an invalid or missing domain.
    UnknownDomain,
    /// The guide description is absent or invalid.
    Description,
    /// The skill name differs from its directory ID.
    SkillName,
    /// A task template directory could not be enumerated cleanly.
    TemplateDirectory(Issue),
    /// A template failed to load or validate.
    Template(Error),
    /// A task area contains an invalid entry.
    TaskDirectory(Issue),
    /// An ID occurs in both task areas.
    Duplicate(TaskId),
    /// A required task entry could not be verified.
    TaskStructure(Error),
    /// The task checkout layout is inconsistent with its declarations.
    Checkout(RepositoryWarning),
    /// A task card is missing or malformed.
    Card(Error),
    /// A task dependency could not be validated.
    Reference(ReferenceIssue),
    /// A material reference in the task card needs review.
    Material,
    /// A registered repository could not be resolved.
    Repository(RepositoryWarning),
    /// A local Git isolation check failed.
    Git,
    /// The workspace worktree registration could not be verified.
    GitRegistration,
    /// Local isolation was skipped because no Git checkout was available.
    NoGit,
    /// Local isolation was skipped because the Git marker was excluded.
    GitExcluded,
    /// Git tracks a path intended for local data.
    Tracked,
    /// A local path is not covered by ignore rules.
    Ignore,
    /// A local repository override lacks a shared declaration.
    UnregisteredRepository(String),
    /// A local link override lacks a shared declaration.
    UnregisteredLink(String),
    /// A direct workspace link did not verify against its declared identity.
    Link(LinkState),
}

impl CheckIssue {
    /// Return the machine-readable diagnostic code used in check reports.
    pub fn code(&self) -> &'static str {
        use CheckIssue::*;
        match self {
            Structure(_) => "structure.invalid",
            EmptyGuide => "guide.empty",
            DiscoveryDirectory(_) => "discovery.directory",
            DiscoveryGuide(_) => "discovery.guide",
            UnknownDomain => "capability.unknown-domain",
            Description => "discovery.description",
            SkillName => "skill.name",
            TemplateDirectory(_) | Template(_) => "template.invalid",
            TaskDirectory(_) | Duplicate(_) | TaskStructure(_) | Checkout(_) => "task.structure",
            Card(_) => "task.card",
            Reference(_) => "task.reference",
            Material => "task.material",
            Repository(_) => "repository.unavailable",
            Git | GitRegistration => "local.git",
            GitExcluded | NoGit => "local.skipped",
            Tracked => "local.tracked",
            Ignore => "local.ignore",
            UnregisteredRepository(_) | UnregisteredLink(_) => "workspace.mapping",
            Link(_) => "workspace.link",
        }
    }

    /// True when this issue alone leaves [`Validation::ok`] true.
    pub fn is_warning(&self) -> bool {
        use CheckIssue::*;
        matches!(
            self,
            EmptyGuide | Description | SkillName | Material | Ignore | GitExcluded | NoGit
        )
    }
}

impl Validation {
    /// True when there are no blocking issues. Warnings remain available in [`Self::findings`].
    pub fn ok(&self) -> bool {
        self.findings.iter().all(|f| f.issue.is_warning())
    }

    pub(crate) fn add(&mut self, path: impl Into<String>, issue: CheckIssue) {
        self.findings.push(Finding {
            path: path.into(),
            issue,
        });
    }
}

impl Workspace {
    /// Inspect visible local structure, guidance, capabilities, task templates,
    /// cards, materials and direct links. Never invoke Git or registered commands.
    /// Invalid settings or a stale root return an error without a partial report.
    pub fn check(&self) -> Result<Validation> {
        self.inspect(false)
    }
    /// Explicit local Git verification. No fetch, push or registered checks.
    pub fn check_git(&self) -> Result<Validation> {
        self.inspect(true)
    }
    fn inspect(&self, git: bool) -> Result<Validation> {
        self.checked_config()?;
        let mut report = Validation::default();
        self.check_guide(&mut report, "AGENTS.md", CheckIssue::Structure);
        if let Err(error) = self.directory_entry("context") {
            report.add("context", CheckIssue::Structure(error));
        }
        self.optional_directories(
            &mut report,
            "",
            &["templates", "repos", "local"],
            CheckIssue::Structure,
        );
        self.check_catalog(&mut report);
        self.check_templates(&mut report);
        self.check_tasks(&mut report, git)?;
        self.check_links(&mut report)?;
        if git {
            self.check_repositories(&mut report, None)?;
            self.check_local(&mut report);
        }
        self.checked_config()?;
        Ok(report)
    }

    // A real directory is enough here. Do not open local data or require
    // permission to list a directory whose contents are outside the check.
    fn directory_entry(&self, path: &str) -> Result<()> {
        self.inspect_entry(path, |parent, name| match parent.kind(name)? {
            crate::files::FileType::Directory => Ok(()),
            _ => Err(Error::NotDirectory),
        })
    }

    fn optional_directories(
        &self,
        report: &mut Validation,
        prefix: &str,
        dirs: &[&str],
        issue: fn(Error) -> CheckIssue,
    ) {
        for dir in dirs {
            let path = format!("{prefix}{dir}");
            if let Err(error) = self.directory_entry(&path)
                && !error.missing()
                && !matches!(error, Error::Excluded)
            {
                report.add(path, issue(error));
            }
        }
    }

    fn check_guide(&self, report: &mut Validation, path: &str, issue: fn(Error) -> CheckIssue) {
        match self.inspect_entry(path, Directory::blank_guide) {
            Ok(true) => report.add(path, CheckIssue::EmptyGuide),
            Ok(false) => (),
            Err(error) => report.add(path, issue(error)),
        }
    }

    fn check_catalog(&self, report: &mut Validation) {
        let (search, _) = self.catalog(None, &[]);
        for issue in search.issues {
            match issue {
                Issue::UnknownDomain(path) => report.add(path, CheckIssue::UnknownDomain),
                Issue::Access { path, error } if path.contains('/') => {
                    report.add(path, CheckIssue::DiscoveryGuide(error))
                }
                Issue::Access { path: ref base, .. }
                | Issue::InvalidDirectoryId { ref base, .. }
                | Issue::UnexpectedLink { ref base, .. } => {
                    report.add(base.clone(), CheckIssue::DiscoveryDirectory(issue));
                }
                Issue::Reference { .. } | Issue::Duplicate { .. } => {
                    unreachable!("catalog never inspects tasks")
                }
            }
        }
        for item in search.items {
            let fields = self.guide_fields(&item);
            if fields.description.is_empty() {
                report.add(&item.path, CheckIssue::Description);
            }
            if item.kind == "skill" && !fields.name.is_empty() && fields.name != item.id {
                report.add(item.path, CheckIssue::SkillName);
            }
        }
    }

    fn check_templates(&self, report: &mut Validation) {
        let scan = self.scan("templates/task");
        for issue in scan.issues {
            report.add("templates/task", CheckIssue::TemplateDirectory(issue));
        }
        // Built-ins have no entries to inspect. Only validate custom sources.
        for kind in scan.names {
            if let Err(error) = self.template(&kind, TemplateLanguage::English) {
                report.add(
                    format!("templates/task/{kind}"),
                    CheckIssue::Template(error),
                );
            }
        }
    }

    fn check_tasks(&self, report: &mut Validation, git: bool) -> Result<()> {
        let mut seen = HashSet::new();
        let mut parents = HashMap::new();
        for area in ["task", "archive"] {
            let scan = self.scan(area);
            for issue in scan.issues {
                report.add(area, CheckIssue::TaskDirectory(issue));
            }
            for name in scan.names {
                let id = TaskId::new(&name)?;
                let base = format!("{area}/{name}");
                if !seen.insert(id.clone()) {
                    report.add(&base, CheckIssue::Duplicate(id.clone()));
                }
                self.check_guide(
                    report,
                    &format!("{base}/AGENTS.md"),
                    CheckIssue::TaskStructure,
                );
                let path = format!("{base}/TASK.md");
                match self.card(area, &id) {
                    Err(error) => report.add(path, CheckIssue::Card(error)),
                    Ok((task, body)) => {
                        self.check_materials(report, &base, &body);
                        if let Err(problem) = self.check_references(&task, &mut parents, false) {
                            report.add(path, CheckIssue::Reference(problem));
                        } else if area == "task" && git && !task.repositories.is_empty() {
                            self.check_repositories(report, Some(&task))?;
                        } else if area == "task"
                            && let Some(warning) = self.layout_warning(&task, false)
                        {
                            report.add(format!("{base}/repos"), CheckIssue::Checkout(warning));
                        }
                    }
                }
                self.optional_directories(
                    report,
                    &format!("{base}/"),
                    &["docs", "repos", "test", "local", "output"],
                    CheckIssue::TaskStructure,
                );
            }
        }
        Ok(())
    }

    fn check_links(&self, report: &mut Validation) -> Result<()> {
        for key in self.config.local.repositories.keys() {
            if !self.config.repositories.contains_key(key) {
                report.add(
                    "workspace-kit.local.json",
                    CheckIssue::UnregisteredRepository(key.clone()),
                );
            }
        }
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

    fn check_materials(&self, report: &mut Validation, base: &str, body: &str) {
        let mut seen = HashSet::new();
        materials::visit(body, |name| {
            if !seen.insert(name) {
                return;
            }
            let path = format!("{base}/{name}");
            if let Err(e) = self.guide(&path)
                && !matches!(e, Error::Excluded)
            {
                report.add(path, CheckIssue::Material);
            }
        });
    }
}
