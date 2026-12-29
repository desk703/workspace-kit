//! Default offline validation. Keep causes typed until a client renders them.
use crate::{
    Directory, Error, Issue, LinkState, ReferenceIssue, RepositoryWarning, Result, TaskId,
    Workspace,
};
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
    /// An optional routing profile is invalid.
    Routing(Error),
    /// Multiple visible tasks refer to one Todo.
    DuplicateTodo,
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
    /// A single-line Domain or Tool description is absent or invalid.
    Description,
    /// A Skill description is absent, blank or too long.
    SkillDescription {
        /// Character limit applied by the Skill reader.
        max_chars: usize,
    },
    /// The required skill name is absent, invalid or differs from its directory ID.
    SkillName,
    /// Multiple visible packages have the same normalized name.
    AmbiguousSkill,
    /// Malformed or oversized YAML header or invalid optional fields.
    SkillMetadata,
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
            Routing(_) => "workspace.routing",
            DuplicateTodo => "task.reference",
            Structure(_) => "structure.invalid",
            EmptyGuide => "guide.empty",
            DiscoveryDirectory(_) => "discovery.directory",
            DiscoveryGuide(_) => "discovery.guide",
            UnknownDomain => "capability.unknown-domain",
            Description | SkillDescription { .. } => "discovery.description",
            SkillName | AmbiguousSkill => "skill.name",
            SkillMetadata => "skill.metadata",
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
            EmptyGuide
                | Description
                | SkillDescription { .. }
                | SkillName
                | AmbiguousSkill
                | SkillMetadata
                | Material
                | Ignore
                | GitExcluded
                | NoGit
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
    /// Inspect visible local structure, guidance, capabilities,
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
        self.check_workspace(&mut report);
        self.check_routing(&mut report);
        self.check_context(&mut report);
        self.check_registry(&mut report);
        self.check_catalog(&mut report);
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
    pub(crate) fn directory_entry(&self, path: &str) -> Result<()> {
        self.inspect_entry(path, |parent, name| match parent.kind(name)? {
            crate::files::FileType::Directory => Ok(()),
            _ => Err(Error::NotDirectory),
        })
    }

    pub(crate) fn optional_directories(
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

    pub(crate) fn check_guide(
        &self,
        report: &mut Validation,
        path: &str,
        issue: fn(Error) -> CheckIssue,
    ) {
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
                Issue::AmbiguousSkill(path) => report.add(path, CheckIssue::AmbiguousSkill),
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
        for entry in search.entries.into_iter().chain(search.check_only) {
            match entry.read(self) {
                Ok(data) => {
                    for issue in data.problems {
                        report.add(&entry.path, issue);
                    }
                }
                Err(Error::Excluded) => (),
                Err(error) => report.add(entry.path, CheckIssue::DiscoveryGuide(error)),
            }
        }
    }
}
