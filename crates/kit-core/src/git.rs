//! Explicit local status, version snapshots and isolation checks. No network operations.
use crate::files::FileType;
use crate::{
    CheckIssue as Issue, Directory, GitStatus, Repository, RepositoryWarning as Warning, Result,
    Task, TaskId, Validation, Workspace, files::clean_absolute,
};
use std::{
    collections::HashSet,
    io::Write,
    path::Path,
    process::{Command, Stdio},
};

fn git(path: &Path) -> Command {
    let mut cmd = Command::new("git");
    cmd.args(["--no-optional-locks", "-c", "core.fsmonitor=false", "-C"])
        .arg(path)
        .stdin(Stdio::null())
        .stderr(Stdio::null());
    for (key, _) in std::env::vars_os() {
        if key
            .to_string_lossy()
            .to_ascii_uppercase()
            .starts_with("GIT_")
        {
            cmd.env_remove(key);
        }
    }
    cmd.env("GIT_NO_LAZY_FETCH", "1")
        .env("GIT_TERMINAL_PROMPT", "0");
    cmd
}

fn run(path: &Path, args: &[&str]) -> Option<String> {
    let data = git(path).args(args).output().ok()?;
    if !data.status.success() {
        return None;
    }
    Some(String::from_utf8_lossy(&data.stdout).trim_end().to_string())
}

impl Workspace {
    // A copied .git file can otherwise select someone else's worktree index.
    fn registration(&self, checkout: &Path) -> Result<bool> {
        let root = self.mapped_directory(checkout, ".git")?;
        match root.kind(".git")? {
            FileType::Directory => return Ok(true),
            FileType::RegularFile => {}
            _ => return Ok(false),
        }
        let (marker, _) = root.read(".git", 64 << 10)?;
        let Some(admin) = marker
            .trim()
            .strip_prefix("gitdir: ")
            .filter(|v| location(v))
        else {
            return Ok(false);
        };
        let admin = clean_absolute(&checkout.join(admin))?;
        let dir = self.mapped_directory(&admin, "gitdir")?;
        let (back, _) = dir.read("gitdir", 64 << 10)?;
        if !location(back.trim()) {
            return Ok(false);
        }
        let back = clean_absolute(&admin.join(back.trim()))?;
        if back.file_name() != Some(".git".as_ref()) {
            return Ok(false);
        }
        let Some(parent) = back.parent() else {
            return Ok(false);
        };
        let actual = self.mapped_directory(parent, ".git")?;
        Ok(root.same_directory(&actual).is_ok())
    }

    /// Inspect local Git state for a named checkout or the selected set.
    /// An unavailable row still carries its reason. No remote is contacted.
    pub fn repository_status(
        &self,
        name: Option<&str>,
        task: Option<&TaskId>,
    ) -> Result<Vec<Repository>> {
        self.checked_config()?;
        let card = task
            .map(|id| self.card("task", id).map(|(t, _)| t))
            .transpose()?;
        let mut rows = self.resolve(name, card.as_ref())?;
        if let Some(card) = card.as_ref()
            && let Some(mut versions) = self.read_versions(card)?
        {
            for row in &mut rows {
                row.expected = versions.repositories.remove(&row.name);
            }
        }
        let compare_versions = rows.iter().any(|row| row.expected.is_some());
        self.inspect_rows(&mut rows, compare_versions);
        self.checked_config()?;
        Ok(rows)
    }
    pub(crate) fn inspect_rows(&self, rows: &mut [Repository], include_submodules: bool) {
        for row in rows {
            if let Some(path) = &row.path {
                match self.git_status(path, &row.id, include_submodules) {
                    Ok(status) => row.status = Some(status),
                    Err(warning) => row.warning = Some(warning),
                }
            }
        }
    }
    fn git_status(
        &self,
        path: &Path,
        id: &str,
        include_submodules: bool,
    ) -> std::result::Result<GitStatus, Warning> {
        if !path.join(".git").try_exists().unwrap_or(false) {
            return Err(Warning::MissingCheckout);
        }
        if !self.registration(path).unwrap_or(false) {
            return Err(Warning::Registration);
        }
        let top = run(path, &["rev-parse", "--show-toplevel"]).ok_or(Warning::Inaccessible)?;
        let root = Directory::root(path).map_err(|_| Warning::Inaccessible)?;
        let actual = Directory::root(Path::new(&top)).map_err(|_| Warning::Root)?;
        root.same_directory(&actual).map_err(|_| Warning::Root)?;
        let origin = run(path, &["remote", "get-url", "origin"]).ok_or(Warning::Origin)?;
        let origin = origin.strip_suffix('/').unwrap_or(&origin);
        let origin = origin.strip_suffix(".git").unwrap_or(origin);
        if !origin
            .strip_suffix(id)
            .is_some_and(|prefix| prefix.ends_with(['/', ':']))
        {
            return Err(Warning::Origin);
        }
        let output = run(
            path,
            &[
                "status",
                "--porcelain=v2",
                "--branch",
                "--untracked-files=normal",
                if include_submodules {
                    "--ignore-submodules=none"
                } else {
                    "--ignore-submodules=all"
                },
            ],
        )
        .ok_or(Warning::Status)?;
        let mut status = GitStatus::default();
        for line in output.lines() {
            if let Some((key, value)) = line
                .strip_prefix("# branch.")
                .and_then(|v| v.split_once(' '))
            {
                match key {
                    "head" => status.branch = value.into(),
                    "oid" => status.commit = value.into(),
                    "upstream" => status.upstream = value.into(),
                    "ab" => status.difference = value.into(),
                    _ => {}
                }
            } else if !line.starts_with("# ") {
                status.modified = true;
            }
        }
        Ok(status)
    }

    pub(crate) fn check_repositories(
        &self,
        report: &mut Validation,
        task: Option<&Task>,
    ) -> Result<()> {
        let mut rows = self.resolve(None, task)?;
        self.inspect_rows(&mut rows, false);
        for row in rows {
            if let Some(warning) = row.warning {
                let path = if row.declared.is_empty() {
                    crate::config::SHARED.to_owned()
                } else {
                    row.declared
                };
                report.add(path, Issue::Repository(warning));
            }
        }
        Ok(())
    }
    pub(crate) fn check_local(&self, report: &mut Validation) {
        if self.config.allow(".git").is_err() {
            report.add(".git", Issue::GitExcluded);
            return;
        }
        let mut found = false;
        for dir in self.root.ancestors() {
            match dir.join(".git").symlink_metadata() {
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
                Err(_) => {
                    report.add(".git", Issue::Git);
                    return;
                }
                Ok(_) => {
                    if !self.registration(dir).unwrap_or(false) {
                        report.add(".git", Issue::GitRegistration);
                        return;
                    }
                    found = true;
                    break;
                }
            }
        }
        if !found {
            report.add(".git", Issue::NoGit);
            return;
        }
        let patterns: Vec<_> = crate::workspace::local_patterns().collect();
        let mut probes: Vec<_> = patterns
            .iter()
            .map(|p| p.replace('*', "wk-check"))
            .collect();
        for area in ["task", "archive"] {
            for id in self.scan(area).names {
                for kind in ["local", "repos"] {
                    let p = format!("{area}/{id}/{kind}/");
                    if self.config.allow(&p).is_ok() {
                        probes.push(p);
                    }
                }
            }
        }
        let Some(tracked) = tracked(&self.root) else {
            report.add(".git", Issue::Git);
            return;
        };
        let Some(ignored) = ignored(&self.root, &probes) else {
            report.add(".gitignore", Issue::Git);
            return;
        };
        for (i, probe) in probes.iter().enumerate() {
            let general = patterns.get(i);
            let name = general.copied().unwrap_or(probe);
            if tracked.contains(name) {
                report.add(name, Issue::Tracked);
            }
            if !ignored.contains(probe) {
                if general.is_none() {
                    let mut parts = probe.split('/');
                    let area = parts.next().unwrap_or_default();
                    let dir = parts.nth(1).unwrap_or_default();
                    if !ignored.contains(&format!("{area}/wk-check/{dir}/")) {
                        continue;
                    }
                }
                report.add(name, Issue::Ignore);
            }
        }
    }
}
fn location(s: &str) -> bool {
    !s.trim().is_empty() && !s.contains(['\n', '\r', '\0'])
}

// Collect only the boundary names. Never put filenames from the index in diagnostics.
fn tracked(path: &Path) -> Option<HashSet<String>> {
    let mut cmd = git(path);
    cmd.args(["ls-files", "-z", "--cached", "--"]);
    for pattern in crate::workspace::local_patterns() {
        cmd.arg(format!(":(glob){}", pattern.trim_end_matches('/')));
        if pattern.ends_with('/') {
            cmd.arg(format!(":(glob){pattern}**"));
        }
    }
    let out = cmd.output().ok()?;
    if !out.status.success() {
        return None;
    }
    let mut tracked = HashSet::new();
    for file in out.stdout.split(|b| *b == 0).filter(|s| !s.is_empty()) {
        let name = String::from_utf8_lossy(file);
        let mut parts = name.split('/');
        let head = parts.next()?;
        let category = match head {
            "task" | "archive" => format!("{head}/*/{}/", parts.nth(1)?),
            "workspace-kit.local.json" => head.to_owned(),
            _ => format!("{head}/"),
        };
        tracked.insert(category);
    }
    Some(tracked)
}

fn ignored(path: &Path, probes: &[String]) -> Option<HashSet<String>> {
    let mut child = git(path)
        .args(["check-ignore", "--no-index", "-z", "--stdin"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .ok()?;
    let mut stdin = child.stdin.take()?;
    let output = std::thread::scope(|scope| {
        let writer = scope.spawn(move || {
            for probe in probes {
                stdin.write_all(probe.as_bytes())?;
                stdin.write_all(&[0])?;
            }
            std::io::Result::Ok(())
        });
        let out = child.wait_with_output().ok()?;
        writer.join().ok()?.ok()?;
        Some(out)
    })?;
    if !matches!(output.status.code(), Some(0 | 1)) {
        return None;
    }
    Some(
        String::from_utf8(output.stdout)
            .ok()?
            .split('\0')
            .map(String::from)
            .collect(),
    )
}
