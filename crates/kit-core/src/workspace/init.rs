//! Initialize exactly the requested directory. The marker is the commit point.
use crate::{
    Config, Directory, Error, Language, Lock, Result, WK_LOCK, Workspace,
    config::SHARED,
    files::{self, InitialFiles},
};
use std::path::Path;

const STAGE: &str = ".wk-init.json";
const GUIDE_STAGE: &str = ".wk-init-guide";
const IGNORE_STAGE: &str = ".wk-init-ignore";
const IGNORE: &str = include_str!("ignore.txt");

pub(crate) fn local_patterns() -> impl Iterator<Item = &'static str> {
    // Only the first block defines mandatory boundaries checked by wk check --git.
    IGNORE
        .lines()
        .take_while(|s| !s.is_empty())
        .map(|s| s.trim_start_matches('/'))
}

fn guide(language: Language) -> &'static str {
    language.text(
        include_str!("workspace.en.txt"),
        include_str!("workspace.zh-CN.txt"),
    )
}

fn generate_id() -> Result<String> {
    // Match the 26 lowercase base32 symbols from the v2 initializer.
    let mut id = String::from("ws-");
    for b in files::random_bytes::<26>()? {
        id.push(b"abcdefghijklmnopqrstuvwxyz234567"[(b & 31) as usize] as char);
    }
    Ok(id)
}

fn vacant_marker(dir: &Directory) -> Result<()> {
    if dir.vacant(SHARED).map_err(|e| e.at(SHARED))? {
        Ok(())
    } else {
        Err(Error::AlreadyInitialized)
    }
}

// Do not adopt scaffolding that first appeared after we inspected the root.
// Its owner could remove or change it before this marker is published.
struct Plan {
    context: Option<Directory>,
    empty: bool,
    missing: Vec<(&'static str, &'static str, &'static str)>,
}

impl Workspace {
    /// Initialize an existing absolute directory and return its pinned root handle.
    /// A missing ID is generated. An omitted or empty name uses the requested
    /// directory's basename. Existing guides and Git rules are left untouched.
    /// If lock cleanup fails, `Error::InitCleanup` reports whether publication succeeded.
    pub fn init(
        requested: &Path,
        id: Option<&str>,
        name: Option<&str>,
        language: Language,
    ) -> Result<Self> {
        let requested = files::clean_absolute(requested)?;
        let root = requested.canonicalize()?;
        let dir = Self::open_dir(&root)?;
        vacant_marker(&dir)?;
        let id = match id {
            Some(id) => id.to_owned(),
            None => generate_id()?,
        };
        let name = match name {
            None | Some("") => requested
                .file_name()
                .unwrap_or(requested.as_os_str())
                .to_str()
                .ok_or(Error::UnsafePath)?,
            Some(name) => name,
        };
        let config = Config::initial(&dir, &id, name)?;
        let data = crate::config::Shared::new(&id, name).encode()?;
        for path in [SHARED, STAGE, WK_LOCK, "context", ".gitignore", "AGENTS.md"] {
            config.allow(path)?;
        }
        let ws = Self::at_root(root, dir, config);
        let plan = ws.preflight(language)?;
        let mut published = false;
        let result = Lock::with(&ws.dir, WK_LOCK, |lock| {
            ws.verify_target(&requested)?;
            ws.publish(&requested, lock, &data, plan)?;
            published = true;
            Ok(())
        });
        match result {
            Ok(()) => Ok(ws),
            Err(Error::Cleanup(_)) => Err(Error::InitCleanup { published }),
            Err(Error::Conflict) => Err(Error::InitChanged),
            Err(error) => Err(error),
        }
    }

    fn check_existing_names(&self) -> Result<()> {
        for slot in ["context", "AGENTS.md", ".gitignore"] {
            self.dir.allow_entry(slot, &self.config)?;
        }
        Ok(())
    }

    // Reject known conflicts before taking the lock. The checks in publish
    // remain necessary because another process can change the directory.
    fn preflight(&self, language: Language) -> Result<Plan> {
        self.check_existing_names()?;
        if !self.dir.vacant(STAGE)? {
            return Err(Error::Occupied(STAGE.into()));
        }
        let mut missing = Vec::new();
        for (name, stage, text) in [
            (".gitignore", IGNORE_STAGE, IGNORE),
            ("AGENTS.md", GUIDE_STAGE, guide(language)),
        ] {
            if self.dir.vacant(name)? {
                self.config.allow(stage)?;
                missing.push((name, stage, text));
            } else {
                self.dir.check_file(name).map_err(|e| e.at(name))?;
            }
        }
        let context = match self.dir.child("context") {
            Ok(context) => Some(context),
            Err(e) if e.missing() => None,
            Err(e) => return Err(e),
        };
        let empty = match &context {
            Some(context) => context.is_empty().map_err(|e| e.at("context"))?,
            None => true,
        };
        if empty {
            self.config.allow("context/.gitkeep")?;
        }
        Ok(Plan {
            context,
            empty,
            missing,
        })
    }

    fn verify_target(&self, requested: &Path) -> Result<()> {
        if requested.canonicalize()? != self.root {
            return Err(Error::InitChanged);
        }
        self.dir.same_directory(&Self::open_dir(&self.root)?)?;
        vacant_marker(&self.dir)?;
        if Config::initial(&self.dir, self.id().as_str(), self.name())? != self.config {
            return Err(Error::InitChanged);
        }
        self.check_existing_names()
    }

    fn publish(&self, requested: &Path, lock: &Lock<'_>, data: &str, plan: Plan) -> Result<()> {
        let dir = &self.dir;
        InitialFiles::publish(dir, |files| {
            // Sync complete files before exposing any of their public names.
            for &(_, stage, text) in &plan.missing {
                files.write(dir, stage, text)?;
            }
            files.write(dir, STAGE, data)?;
            files.check()?;
            // The process umask may have made the marker unreadable.
            if dir.read(STAGE, 64 << 10).map_err(|e| e.at(STAGE))?.0 != data {
                return Err(Error::InitChanged);
            }
            self.verify_target(requested)?;
            let mut finish = |context: &Directory| {
                InitialFiles::publish(dir, |keep| {
                    context.same_directory(&dir.child("context")?)?;
                    if context.is_empty().map_err(|e| e.at("context"))? != plan.empty {
                        return Err(Error::InitChanged);
                    }
                    if plan.empty {
                        keep.placeholder(context)?;
                    }
                    self.verify_target(requested)?;
                    lock.check()?;
                    for &(name, stage, _) in &plan.missing {
                        files.expose(stage, name)?;
                    }
                    for name in [".gitignore", "AGENTS.md"] {
                        dir.check_file(name).map_err(|e| e.at(name))?;
                    }
                    context.same_directory(&dir.child("context")?)?;
                    files.check()?;
                    keep.check()?;
                    self.verify_target(requested)?;
                    lock.check()?;
                    files.expose(STAGE, SHARED)
                })
            };
            if let Some(context) = plan.context {
                finish(&context)
            } else {
                dir.with_new_context(finish)
            }
        })
    }
}
