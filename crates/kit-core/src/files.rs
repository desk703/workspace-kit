//! Shared limits, publication and cleanup rules over directory-relative operations.
use crate::{Config, Error, Result};
use std::{
    fs::File,
    io::{Read, Write},
    path::{Component, Path, PathBuf},
};
#[cfg(unix)]
#[path = "files/unix.rs"]
mod platform;
#[cfg(windows)]
#[path = "files/windows.rs"]
mod platform;
pub(crate) use platform::{Directory, FileType, random_bytes};
use platform::{Entry, ModeBits};
/// Clean an absolute path lexically without consulting the filesystem. Parent
/// components cancel the preceding name even if it is a symlink or missing.
/// Mappings use only this step. Workspace selection then resolves symlinks.
pub(crate) fn clean_absolute(path: &Path) -> Result<PathBuf> {
    if !path.is_absolute() {
        return Err(Error::Outside);
    }
    let mut clean = PathBuf::new();
    for part in path.components() {
        match part {
            Component::RootDir => clean.push(part.as_os_str()),
            Component::CurDir => (),
            Component::Normal(name) => clean.push(name),
            Component::ParentDir => {
                clean.pop();
            }
            Component::Prefix(prefix) => clean.push(prefix.as_os_str()),
        }
    }
    Ok(clean)
}

pub(crate) fn marker_exists(path: &Path) -> Result<bool> {
    match path.symlink_metadata() {
        Ok(_) => Ok(true),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(e) => Err(e.into()),
    }
}

fn component(name: &str) -> Result<()> {
    if name.is_empty() || matches!(name, "." | "..") || name.contains(['/', '\\', ':', '\0']) {
        return Err(Error::UnsafePath);
    }
    #[cfg(windows)]
    platform::valid_name(name)?;
    Ok(())
}
impl Directory {
    pub(crate) fn discovered_child(&self, name: &str, policy: &Config) -> Result<Self> {
        let child = self.checked_child(name, policy)?;
        for marker in ["workspace-kit.json", ".git"] {
            match child.kind(marker) {
                Err(e) if e.missing() => (),
                Ok(_) => return Err(Error::Conflict),
                Err(e) => return Err(e),
            }
        }
        Ok(child)
    }
    /// Consult the directory itself. Only ENOENT means an optional name
    /// is absent. Never traverse a marker or dereference a link.
    pub(crate) fn lookup(&self, name: &str) -> Result<Option<FileType>> {
        match self.kind(name) {
            Ok(kind) => Ok(Some(kind)),
            Err(e) if e.missing() => Ok(None),
            Err(e) => Err(e),
        }
    }

    pub(crate) fn check_file(&self, name: &str) -> Result<()> {
        component(name)?;
        if self.kind(name)? != FileType::RegularFile {
            return Err(Error::NotFile);
        }
        Ok(())
    }
    pub(crate) fn read(&self, name: &str, limit: usize) -> Result<(String, u32)> {
        let f = self.open_file(name)?;
        let metadata = f.metadata()?;
        if metadata.len() > limit as u64 {
            return Err(Error::TooLarge);
        }
        let mut text = String::new();
        f.take(limit as u64 + 1)
            .read_to_string(&mut text)
            .map_err(|e| {
                if e.kind() == std::io::ErrorKind::InvalidData {
                    Error::InvalidEncoding
                } else {
                    e.into()
                }
            })?;
        if text.len() > limit {
            return Err(Error::TooLarge);
        }
        Ok((text, platform::permissions(&metadata)))
    }
    // Read only enough of a guide to tell if it contains non-whitespace.
    // Do not impose a size limit or allocate a buffer per line.
    pub(crate) fn blank_guide(&self, name: &str) -> Result<bool> {
        use std::io::BufReader;
        let mut bytes = BufReader::new(self.open_file(name)?).bytes();
        while let Some(first) = bytes.next() {
            let first = first?;
            if first.is_ascii() {
                if !(first as char).is_whitespace() {
                    return Ok(false);
                }
                continue;
            }
            // All non-ASCII whitespace code points fit in two or three
            // UTF-8 bytes. Invalid bytes count as content, as in ReadRune.
            let width = match first {
                0xc2..=0xdf => 2,
                0xe0..=0xef => 3,
                _ => return Ok(false),
            };
            let mut rune = [first; 3];
            for next in &mut rune[1..width] {
                let Some(b) = bytes.next() else {
                    return Ok(false);
                };
                *next = b?;
            }
            if !std::str::from_utf8(&rune[..width]).is_ok_and(|s| s.trim().is_empty()) {
                return Ok(false);
            }
        }
        Ok(true)
    }

    pub(crate) fn reader(&self, name: &str) -> Result<impl Read> {
        self.open_file(name)
    }

    pub(crate) fn guide_prefix(&self, name: &str) -> Result<Vec<u8>> {
        let mut bytes = Vec::new();
        self.open_file(name)?.take(4096).read_to_end(&mut bytes)?;
        Ok(bytes)
    }
}

/// Pin an exclusively created file until it is published or explicitly removed.
pub(crate) struct ExclusiveFile<'a> {
    directory: &'a Directory,
    file: File,
    name: &'static str,
    armed: bool,
}
impl<'a> ExclusiveFile<'a> {
    fn create(directory: &'a Directory, name: &'static str, mode: ModeBits) -> Result<Self> {
        component(name)?;
        let file = directory.create_file(name, mode)?;
        Ok(Self {
            directory,
            file,
            name,
            armed: true,
        })
    }

    pub(crate) fn with<T>(
        directory: &Directory,
        name: &'static str,
        op: impl FnOnce(&mut ExclusiveFile<'_>) -> Result<T>,
    ) -> Result<T> {
        let mut lock = ExclusiveFile::create(directory, name, 0o600).map_err(|e| match e {
            Error::Io(e) if e.kind() == std::io::ErrorKind::AlreadyExists => Error::Busy(name),
            e => e,
        })?;
        let result = op(&mut lock);
        lock.release().map_err(|_| Error::Cleanup(name))?;
        result
    }
    pub(crate) fn check(&self) -> Result<()> {
        let named = self.directory.entry(self.name)?;
        if !named.same(&Entry::file(&self.file)?) || !named.single() {
            return Err(Error::UnsafePath);
        }
        Ok(())
    }
    fn release(&mut self) -> Result<()> {
        if self.armed {
            self.armed = false;
            self.check()?;
            self.directory.remove(self.name, false)?;
        }
        Ok(())
    }
    pub(crate) fn write(&mut self, text: &str, mode: u32) -> Result<()> {
        self.check()?;
        self.file.write_all(text.as_bytes())?;
        platform::set_mode(&self.file, mode)?;
        self.file.sync_all()?;
        Ok(())
    }
    pub(crate) fn replace(&mut self, name: &str) -> Result<()> {
        component(name)?;
        self.check()?;
        self.directory.replace(self.name, name)?;
        self.armed = false;
        Ok(())
    }
}
impl Drop for ExclusiveFile<'_> {
    fn drop(&mut self) {
        let _ = self.release();
    }
}

/// Unlike task staging, initialization can add files to populated directories.
/// Keep the parents and new files pinned. Never enumerate or delete unrelated entries.
struct PendingFile<'a> {
    file: ExclusiveFile<'a>,
    expected: &'a str,
    partial: bool,
    exposed: bool,
}

#[derive(Default)]
pub(crate) struct InitialFiles<'a>(Vec<PendingFile<'a>>);

impl<'a> InitialFiles<'a> {
    pub(crate) fn publish(
        root: &Directory,
        op: impl FnOnce(&mut Self) -> Result<()>,
    ) -> Result<()> {
        let mut files = Self::default();
        let result = op(&mut files);
        let mut cleanup_failed = false;
        // A concurrently published marker may already depend on our visible files.
        for pending in files.0.iter_mut().rev() {
            let file = &mut pending.file;
            if result.is_ok() || (pending.exposed && root.claimed()) {
                file.armed = false;
            } else if !Self::matches(file, pending.expected, pending.partial) {
                // A new owner may have replaced or edited the file.
                file.armed = false;
                cleanup_failed = true;
            } else if file.release().is_err() {
                cleanup_failed = true;
            }
        }
        if cleanup_failed {
            Err(Error::StagingCleanup)
        } else {
            result
        }
    }

    pub(crate) fn write(
        &mut self,
        dir: &'a Directory,
        name: &'static str,
        text: &'a str,
    ) -> Result<()> {
        let mut entry = ExclusiveFile::create(dir, name, 0o644).map_err(|e| e.at(name))?;
        let result = entry
            .file
            .write_all(text.as_bytes())
            .and_then(|()| entry.file.sync_all());
        self.0.push(PendingFile {
            file: entry,
            expected: text,
            partial: result.is_err(),
            exposed: false,
        });
        result.map_err(|e| Error::from(e).at(name))
    }

    /// The empty placeholder is complete at exclusive creation.
    pub(crate) fn placeholder(&mut self, dir: &'a Directory) -> Result<()> {
        let file =
            ExclusiveFile::create(dir, ".gitkeep", 0o644).map_err(|e| e.at("context/.gitkeep"))?;
        let result = file.file.sync_all();
        self.0.push(PendingFile {
            file,
            expected: "",
            partial: false,
            exposed: true,
        });
        result.map_err(|e| Error::from(e).at("context/.gitkeep"))
    }

    pub(crate) fn expose(&mut self, from: &'static str, to: &'static str) -> Result<()> {
        let pending = self
            .0
            .iter_mut()
            .find(|f| f.file.name == from)
            .ok_or(Error::InitChanged)?;
        let file = &mut pending.file;
        file.check()?;
        file.directory
            .rename_new(from, file.directory, to)
            .map_err(|e| e.at(to))?;
        file.name = to;
        pending.exposed = true;
        Ok(())
    }

    fn matches(file: &ExclusiveFile<'_>, expected: &str, partial: bool) -> bool {
        let Ok(info) = file.file.metadata() else {
            return false;
        };
        if info.len() > expected.len() as u64 || (!partial && info.len() != expected.len() as u64) {
            return false;
        }
        let mut bytes = vec![0; info.len() as usize];
        platform::matches(&file.file, &mut bytes) && expected.as_bytes().starts_with(&bytes)
    }

    pub(crate) fn check(&self) -> Result<()> {
        for pending in &self.0 {
            pending.file.check().map_err(|_| Error::InitChanged)?;
            if !Self::matches(&pending.file, pending.expected, false) {
                return Err(Error::InitChanged);
            }
        }
        Ok(())
    }
}

impl Directory {
    pub(crate) fn vacant(&self, name: &str) -> Result<bool> {
        Ok(self.lookup(name)?.is_none())
    }

    /// Undo a newly created empty directory on failure. Do not remove a
    /// pre-existing directory or a replacement installed by another process.
    pub(crate) fn with_new_dir<T>(
        &self,
        name: &str,
        mode: ModeBits,
        op: impl FnOnce(&Directory) -> Result<T>,
    ) -> Result<T> {
        self.with_directory(name, mode, op, || false)
    }

    fn claimed(&self) -> bool {
        !self.vacant(crate::config::SHARED).unwrap_or(false)
    }

    pub(crate) fn with_new_context(&self, op: impl FnOnce(&Directory) -> Result<()>) -> Result<()> {
        self.with_directory("context", 0o755, op, || self.claimed())
    }

    fn with_directory<T>(
        &self,
        name: &str,
        mode: ModeBits,
        op: impl FnOnce(&Directory) -> Result<T>,
        claimed: impl FnOnce() -> bool,
    ) -> Result<T> {
        component(name)?;
        self.create_dir(name, mode)?;
        let named = self.entry(name)?;
        let result = self.child(name).and_then(|dir| {
            if !named.same(&dir.here()?) {
                return Err(Error::Conflict);
            }
            op(&dir)
        });
        if result.is_err()
            && !claimed()
            && (!self.entry(name).is_ok_and(|st| st.same(&named))
                || self.remove(name, true).is_err())
        {
            return Err(Error::StagingCleanup);
        }
        result
    }
}
/// Only remove files and directories that this transaction created. Reverse
/// order keeps parent handles reachable and leaves any unexpected entries alone.
pub(crate) struct Staging<'a> {
    root: &'a Directory,
    created: Vec<(String, Entry)>,
}

impl<'a> Staging<'a> {
    pub(crate) fn with<T>(
        root: &'a Directory,
        op: impl FnOnce(&mut Self) -> Result<T>,
    ) -> Result<T> {
        let mut pending = Self {
            root,
            created: Vec::new(),
        };
        let result = op(&mut pending);
        if result.is_err() {
            for (path, original) in pending.created.iter().rev() {
                let (dir, name) = pending.parent(path).map_err(|_| Error::StagingCleanup)?;
                if !dir.entry(name).is_ok_and(|st| st.same(original))
                    || dir.remove(name, original.is_dir()).is_err()
                {
                    return Err(Error::StagingCleanup);
                }
            }
        }
        result
    }

    // A private staging directory starts empty. Count all entries as well as
    // checking identity so that an unexpected child cannot be published.
    pub(crate) fn check(&self) -> Result<()> {
        let mut count = self.root.entries()?.len();
        for (path, original) in &self.created {
            let (dir, name) = self.parent(path)?;
            let current = dir.entry(name)?;
            if !original.same(&current) {
                return Err(Error::Conflict);
            }
            if original.is_dir() {
                count += dir.child(name)?.entries()?.len();
            } else if !current.single() || current.size() != original.size() {
                return Err(Error::Conflict);
            }
        }
        if count != self.created.len() {
            return Err(Error::Conflict);
        }
        Ok(())
    }

    fn parent<'p>(&self, path: &'p str) -> Result<(Directory, &'p str)> {
        let (dir, name) = match path.rsplit_once('/') {
            Some((prefix, name)) => (self.root.child(prefix)?, name),
            None => (self.root.duplicate()?, path),
        };
        component(name)?;
        Ok((dir, name))
    }

    #[cfg(test)]
    /// The volume can identify distinct Unicode spellings as one directory.
    /// Only reuse a directory we already created. Never adopt a preexisting
    /// object or record a second cleanup operation for the same inode.
    pub(crate) fn mkdir(&mut self, path: &str) -> Result<()> {
        let (dir, name) = self.parent(path)?;
        let created = match dir.create_dir(name, 0o755) {
            Ok(()) => true,
            Err(Error::Io(e)) if e.kind() == std::io::ErrorKind::AlreadyExists => false,
            Err(e) => return Err(e),
        };
        let info = dir.entry(name)?;
        if !info.is_dir() {
            return Err(Error::Conflict);
        }
        if !created {
            return if self
                .created
                .iter()
                .any(|(_, original)| original.is_dir() && original.same(&info))
            {
                Ok(())
            } else {
                Err(Error::Conflict)
            };
        }
        self.created.push((path.to_owned(), info));
        Ok(())
    }

    pub(crate) fn write(&mut self, path: &str, text: &str) -> Result<()> {
        let (dir, name) = self.parent(path)?;
        let mut file = dir.create_file(name, 0o644)?;
        self.created.push((path.to_string(), Entry::file(&file)?));
        file.write_all(text.as_bytes())?;
        file.sync_all()?;
        if let Some((_, info)) = self.created.last_mut() {
            *info = Entry::file(&file)?;
        }
        Ok(())
    }
}
