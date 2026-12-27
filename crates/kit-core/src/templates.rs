//! Passive templates. Resolve and validate the entire output layout before staging files.
use crate::files::FileType;
use crate::{
    Change, Directory, Error, Result, Status, Task, TaskId, TemplateIssue as Problem, Workspace,
    card,
};
use serde::Serialize;
use std::collections::{BTreeMap, HashMap};

/// Language for generated cards and workspace or task instructions. Custom text stays intact.
#[derive(Clone, Copy, Debug, Default)]
pub enum TemplateLanguage {
    /// Generate English labels and guidance by default.
    #[default]
    English,
    /// Generate Chinese labels and guidance.
    Chinese,
}

impl TemplateLanguage {
    pub(crate) fn text<'a>(self, en: &'a str, zh: &'a str) -> &'a str {
        match self {
            Self::English => en,
            Self::Chinese => zh,
        }
    }

    fn instructions(self) -> &'static str {
        self.text(
            "# Task\n\nRun wk from this task. Read TASK.md for goal, authorization, current work and next step. Follow workspace guidance. Use wk find for domains, skills and tools and read only relevant sources. Ask before expanding scope or creating another task, including a child. Keep questions, discussions and reviews read-only. When authorized to proceed, record decisions, evidence and next step on this card.\n\ndocs/ for review, repos/ for isolated checkouts, test/ for verification, output/ for deliverables, local/ for private inputs and evidence. Create as needed.\n",
            "# 任务入口\n\n先在这里运行 wk，读取 TASK.md 中的目标、授权、本轮工作与下一步。遵循工作区约定，用 wk find 查找领域、技能和工具，按需读取相关资料。新增任务（含子任务）或超出范围前须有人的明确授权。仅查询、讨论或审阅时不要修改任务卡。获准推进工作时再把决定、证据和下一步写回原卡。\n\ndocs/ 审阅文档，repos/ 独立工作副本，test/ 专项验证，output/ 交付成果，local/ 本机输入与证据。按需创建。\n",
        )
    }
}

/// Catalog entries contain only the kind, source and optional description.
/// An explicit preview also contains output names, card and instructions.
#[derive(Debug, Default, Serialize)]
pub struct Template {
    /// Template key accepted by [`crate::TaskEditor::create`].
    pub kind: String,
    /// Either `builtin` or the workspace-relative template directory.
    pub source: String,
    /// Short description for the template picker.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub description: String,
    /// Directory names relative to the new task.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub directories: Vec<String>,
    /// File names relative to the new task.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub files: Vec<String>,
    /// Rendered `TASK.md` preview when a full template was requested.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub card: String,
    /// Rendered `AGENTS.md` preview when a full template was requested.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub instructions: String,
    #[serde(skip)]
    pub(crate) material: BTreeMap<String, String>,
}

struct Starter {
    kind: &'static str,
    dirs: &'static [&'static str],
    description: (&'static str, &'static str),
    headings: (&'static str, &'static str),
}

const BUILTINS: &[Starter] = &[
    Starter {
        kind: "general",
        dirs: &[],
        description: ("General work", "通用工作"),
        headings: ("", ""),
    },
    Starter {
        kind: "dev",
        dirs: &["docs", "repos", "test", "local"],
        description: ("Development and acceptance", "开发与验收"),
        headings: (
            "Repositories, baseline and existing changes|Allowed changes and design|Checks, exclusions and delivery",
            "仓库、基线与已有修改|允许改动和设计|验证范围、未覆盖项与交付",
        ),
    },
    Starter {
        kind: "debug",
        dirs: &["docs", "test", "local"],
        description: ("Investigate a problem", "排障与回归"),
        headings: (
            "Symptoms, impact and environment|Observed facts and hypotheses|Ruled out|Root cause, fix and regression",
            "现象、影响与环境版本|观测事实与假设|已排除方向|根因、修复与回归",
        ),
    },
    Starter {
        kind: "research",
        dirs: &["docs", "output", "local"],
        description: ("Research a question", "调研与判断"),
        headings: (
            "Questions and assumptions|Sources, evidence and counterexamples|Findings, limits and reuse",
            "研究问题与假设|来源、证据与反例|判断、适用边界与反哺",
        ),
    },
];

impl Starter {
    fn summary(&self, lang: TemplateLanguage) -> Template {
        Template {
            kind: self.kind.into(),
            source: "builtin".into(),
            description: lang.text(self.description.0, self.description.1).into(),
            ..Template::default()
        }
    }

    fn full(&self, lang: TemplateLanguage) -> Template {
        let mut t = self.summary(lang);
        t.directories = self.dirs.iter().map(|s| (*s).to_owned()).collect();
        t.card = match lang {
            TemplateLanguage::English => format!(
                "# <task-id>\n\n- Kind: {}\n- Status: planned\n- Next:\n- Parent:\n- Domain:\n- Related:\n- Repos:\n- Task Copies:\n",
                self.kind
            ),
            TemplateLanguage::Chinese => format!(
                "# <task-id>\n\n- 类型：{}\n- 当前状态：计划中\n- 下一步：\n- 父任务：\n- 主领域：\n- 关联领域：\n- 仓库：\n- 任务副本：\n",
                self.kind
            ),
        };
        for group in [
            lang.text(
                "Goal|Scope and authorization|Current work|Decisions",
                "目标|范围与授权|本轮工作|关键决策",
            ),
            lang.text(self.headings.0, self.headings.1),
            lang.text("Acceptance and evidence|Materials", "验收与证据|相关材料"),
        ] {
            for title in group.split('|').filter(|s| !s.is_empty()) {
                t.card.push_str(&format!("\n## {title}\n"));
            }
        }
        t
    }
}

impl Workspace {
    /// List visible names without opening template bodies. Custom kinds override built-ins.
    pub fn templates(&self, lang: TemplateLanguage) -> Result<Vec<Template>> {
        self.checked_config()?;
        let mut catalog = BTreeMap::new();
        for item in BUILTINS {
            let path = format!("templates/task/{}", item.kind);
            if self.config.allow(&path).is_ok()
                && !(self.config.has_exclusions()
                    && matches!(self.directory(&path), Err(Error::Excluded)))
            {
                catalog.insert(item.kind.to_owned(), item.summary(lang));
            }
        }
        let scan = self.scan("templates/task");
        if let Some(issue) = scan.issues.into_iter().next() {
            return Err(match issue {
                crate::Issue::Access { error, .. } => error,
                crate::Issue::InvalidDirectoryId { id, .. } => {
                    Error::Template(Problem::DirectoryId(id))
                }
                crate::Issue::UnexpectedLink { path, .. } => Error::Template(Problem::Link(path)),
                _ => Error::UnsafePath,
            });
        }
        for kind in scan.names {
            catalog.insert(
                kind.clone(),
                Template {
                    source: format!("templates/task/{kind}"),
                    kind,
                    ..Template::default()
                },
            );
        }
        Ok(catalog.into_values().collect())
    }

    /// Load the selected template, validating references, generated names and file limits.
    /// No files are created or executed.
    pub fn template(&self, kind: &str, lang: TemplateLanguage) -> Result<Template> {
        self.checked_config()?;
        let kind_id = TaskId::new(kind).map_err(|_| Error::Template(Problem::Kind(kind.into())))?;
        let source = format!("templates/task/{kind}");
        let names = OutputNames::at(self)?;
        let mut t = match self.directory(&source) {
            Ok(dir) => {
                let mut t = Template {
                    kind: kind.to_owned(),
                    source,
                    ..Template::default()
                };
                t.read_tree(self, &dir, names)?;
                t
            }
            Err(e) if e.missing() => BUILTINS
                .iter()
                .find(|b| b.kind == kind)
                .ok_or_else(|| Error::Template(Problem::Unknown(kind.into())))?
                .full(lang),
            Err(e) => return Err(e),
        };
        t.instructions.insert_str(0, lang.instructions());
        t.card = card::render_template(&t.card, kind, &Change::default())?;
        // No task ID is reserved by a preview. A parent named like the kind is legal.
        let task = Task::parse(&kind_id, &t.card)?;
        if task.status != Status::Planned || task.kind != kind {
            return Err(Error::Template(Problem::Planned(kind.into())));
        }
        self.validate_references(&task, true)?;
        t.plan_outputs(self, &task, names)?;
        Ok(t)
    }
}

/// Reserved output names use the destination's naming rules. Exclusions
/// continue to match the original spelling of each component.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) struct OutputNames {
    pub(super) folded: bool,
}

impl OutputNames {
    fn at(ws: &Workspace) -> Result<Self> {
        Self::for_entry(&ws.dir, "workspace-kit.json")
    }

    /// The entry must have at least one lowercase ASCII character.
    pub(super) fn for_entry(parent: &Directory, name: &str) -> Result<Self> {
        let upper = name.to_ascii_uppercase();
        if name == upper {
            return Err(Error::UnsafePath);
        }
        Ok(Self {
            folded: parent.aliases(name, &upper)?,
        })
    }

    fn key(self, path: &str) -> String {
        if self.folded {
            path.to_lowercase()
        } else {
            path.to_owned()
        }
    }

    fn portable(self, path: &str) -> bool {
        !path.contains(['\\', ':', '\0'])
            && path.split('/').all(|name| {
                !name.is_empty()
                    && !name.starts_with('.')
                    && !matches!(
                        self.key(name).as_str(),
                        "workspace-kit.json" | "workspace-kit.local.json"
                    )
            })
    }
}

/// Only directories in this plan may be created. Ancestors precede children
/// and identical declarations share one entry. Different spellings may not
/// silently merge two outputs on a case-insensitive volume.
pub(crate) struct OutputPlan<'a> {
    pub(super) names: OutputNames,
    pub(crate) directories: Vec<&'a str>,
    pub(crate) ignore: Option<String>,
}

impl OutputPlan<'_> {
    pub(crate) fn verify(&self, root: &Directory, task: &Task) -> Result<()> {
        // Recheck actual slots before publication, including a task area on
        // another mount and aliases beyond simple case conversion.
        for path in std::iter::once("").chain(self.directories.iter().copied()) {
            let child;
            let dir = if path.is_empty() {
                root
            } else {
                child = root.child(path)?;
                &child
            };
            for marker in ["workspace-kit.json", "workspace-kit.local.json"] {
                if !dir.vacant(marker)? {
                    return Err(Error::Template(Problem::Entry(format!("{path}/{marker}"))));
                }
            }
        }
        for name in TASK_DIRS {
            if let Some(kind) = root.lookup(name)?
                && kind != FileType::Directory
            {
                return Err(Error::Template(Problem::ExpectedDirectory(name.into())));
            }
        }
        if !root.vacant("repo")? {
            return Err(Error::Template(Problem::CheckoutDirectory("repo".into())));
        }
        if !root.vacant("repos")? {
            let repos = root.child("repos")?;
            for entry in repos.entries()? {
                let name = entry.to_str().ok_or(Error::UnsafePath)?;
                if repos.kind(name)? != FileType::Directory
                    || !task.task_copies.iter().any(|id| id == name)
                {
                    return Err(Error::Template(Problem::CheckoutDirectory(format!(
                        "repos/{name}"
                    ))));
                }
            }
        }
        if !root.vacant("local")? {
            if self.ignore.is_none() {
                return Err(Error::UnsafePath);
            }
            root.child("local")?.check_file(".gitignore")?;
        } else if self.ignore.is_some() {
            return Err(Error::UnsafePath);
        }
        Ok(())
    }
}

const TASK_DIRS: [&str; 5] = ["docs", "test", "output", "local", "repos"];

impl Template {
    fn read_tree(&mut self, ws: &Workspace, root: &Directory, names: OutputNames) -> Result<()> {
        // Depth-first lexical order is part of the v2 directory and file arrays.
        let mut pending = Vec::new();
        let mut total = 0;
        let mut count = 0;
        let mut queue = |dir: &Directory, prefix: &str, pending: &mut Vec<String>| -> Result<()> {
            for marker in ["workspace-kit.json", "workspace-kit.local.json"] {
                if !dir.vacant(marker)? {
                    return Err(Error::Template(Problem::Entry(format!("{prefix}{marker}"))));
                }
            }
            let entries = dir.entries()?;
            count += entries.len();
            if count > 512 {
                return Err(Error::Template(Problem::EntryLimit));
            }
            for entry in entries.into_iter().rev() {
                let name = entry.into_string().map_err(|_| Error::UnsafePath)?;
                pending.push(format!("{prefix}{name}"));
            }
            Ok(())
        };
        queue(root, "", &mut pending)?;
        while let Some(path) = pending.pop() {
            ws.config.allow(&path)?;
            if !names.portable(&path) {
                return Err(Error::Template(Problem::Entry(path)));
            }
            if names.folded
                && ["TASK.md", "AGENTS.md", "directories.txt"]
                    .iter()
                    .any(|&special| path != special && path.eq_ignore_ascii_case(special))
            {
                return Err(Error::Template(Problem::Alias(path)));
            }
            let parent;
            let (dir, name) = if let Some((base, name)) = path.rsplit_once('/') {
                parent = root.child(base)?;
                (&parent, name)
            } else {
                (root, path.as_str())
            };
            match dir.kind(name)? {
                FileType::Directory => {
                    queue(&dir.child(name)?, &format!("{path}/"), &mut pending)?;
                    self.directories.push(path);
                    continue;
                }
                FileType::RegularFile => (),
                _ => {
                    return Err(Error::Template(Problem::Entry(path)));
                }
            }
            let (text, _) = dir.read(name, 64 << 10).map_err(|e| {
                match e {
                    Error::TooLarge => Error::Template(Problem::Size),
                    Error::InvalidEncoding => return Error::Template(Problem::Encoding).at(&path),
                    other => other,
                }
                .at(&format!("{}/{path}", self.source))
            })?;
            total += text.len();
            if total > 4 << 20 {
                return Err(Error::Template(Problem::Total));
            }
            match path.as_str() {
                "TASK.md" => self.card = text,
                "AGENTS.md" => self.instructions = format!("\n{text}"),
                "directories.txt" => {
                    self.read_directories(ws, root, names, &path, &text)?;
                }
                _ => {
                    self.files.push(path.clone());
                    self.material.insert(path, text);
                }
            }
        }
        Ok(())
    }

    fn read_directories(
        &mut self,
        ws: &Workspace,
        root: &Directory,
        names: OutputNames,
        manifest: &str,
        text: &str,
    ) -> Result<()> {
        // The manifest is the only source file without an output slot.
        // Compare its full relative name, so a nested file with the same
        // basename (or another hard link) is still published material.
        let input = names.key(manifest);
        for line in text.lines().map(str::trim).filter(|s| !s.is_empty()) {
            if !names.portable(line) {
                return Err(Error::Template(Problem::Directory(line.into())));
            }
            // Report the declaring file, never the protected path.
            ws.config.allow(line).map_err(|e| e.at(manifest))?;
            // Check actual material prefixes for volume-specific aliases,
            // including Unicode equivalence. plan_outputs checks every
            // declaration against generated files and reserved slots.
            match root.child(line) {
                Ok(_) => (),
                Err(e) if e.missing() => (),
                Err(Error::At { path, source }) if matches!(*source, Error::NotDirectory) => {
                    if names.key(&path) != input {
                        return Err(Error::Template(Problem::Collision(path)));
                    }
                }
                Err(e) => return Err(e),
            }
            self.directories.push(line.to_owned());
        }
        Ok(())
    }

    pub(crate) fn outputs(&self, ws: &Workspace, task: &Task) -> Result<OutputPlan<'_>> {
        self.plan_outputs(ws, task, OutputNames::at(ws)?)
    }

    pub(super) fn plan_outputs(
        &self,
        ws: &Workspace,
        task: &Task,
        names: OutputNames,
    ) -> Result<OutputPlan<'_>> {
        let mut files = HashMap::new();
        for file in ["AGENTS.md", "TASK.md"]
            .into_iter()
            .chain(self.files.iter().map(String::as_str))
        {
            ws.config.allow(file)?;
            if !names.portable(file) {
                return Err(Error::Template(Problem::Entry(file.into())));
            }
            let key = names.key(file);
            if TASK_DIRS.contains(&key.as_str()) {
                return Err(Error::Template(Problem::ExpectedDirectory(file.into())));
            }
            if key == "repo" || key.rsplit_once('/').is_some_and(|(dir, _)| dir == "repos") {
                return Err(Error::Template(Problem::CheckoutFile(file.into())));
            }
            if files.insert(key, file).is_some() {
                return Err(Error::Template(Problem::Alias(file.into())));
            }
        }
        let mut plan = OutputPlan {
            names,
            directories: Vec::new(),
            ignore: None,
        };
        let mut dirs = HashMap::new();
        for dir in &self.directories {
            ws.config.allow(dir)?;
            if !names.portable(dir) {
                return Err(Error::Template(Problem::Directory(dir.into())));
            }
            for end in dir
                .match_indices('/')
                .map(|(index, _)| index)
                .chain(std::iter::once(dir.len()))
            {
                let path = &dir[..end];
                let key = names.key(path);
                if files.contains_key(&key) {
                    return Err(Error::Template(Problem::Collision(path.into())));
                }
                if key == "repo"
                    || path.split_once('/').is_some_and(|(base, name)| {
                        names.key(base) == "repos"
                            && !name.contains('/')
                            && !task.task_copies.iter().any(|s| s == name)
                    })
                {
                    return Err(Error::Template(Problem::CheckoutDirectory(path.into())));
                }
                if key == "local" {
                    let ignore = format!("{path}/.gitignore");
                    ws.config.allow("local/.gitignore")?;
                    ws.config.allow(&ignore)?;
                    plan.ignore = Some(ignore);
                }
                match dirs.insert(key, path) {
                    Some(old) if old != path => {
                        return Err(Error::Template(Problem::Alias(path.into())));
                    }
                    None => plan.directories.push(path),
                    _ => (),
                }
            }
        }
        Ok(plan)
    }
}
