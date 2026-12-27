//! Windows directory boundary. Keep identity handles shareable for the life
//! of a workspace. While accessing a name deny deletion of each parent in
//! turn and reject all reparse points, including junctions.
use super::{Config, Error, Result, component};
use std::{
    ffi::OsString,
    fs::{self, File, OpenOptions},
    io::{self, Read, Seek, SeekFrom},
    os::windows::{
        ffi::OsStrExt,
        fs::{MetadataExt, OpenOptionsExt},
    },
    path::{Component, Path, PathBuf},
};
use windows_sys::Win32::Storage::FileSystem::{
    FILE_ATTRIBUTE_REPARSE_POINT, FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OPEN_REPARSE_POINT,
    FILE_READ_ATTRIBUTES, FILE_SHARE_DELETE, FILE_SHARE_READ, FILE_SHARE_WRITE, MoveFileExW,
};

pub(super) type ModeBits = u32;

pub(crate) fn random_bytes<const N: usize>() -> Result<[u8; N]> {
    let mut bytes = [0; N];
    getrandom::fill(&mut bytes).map_err(|_| io::Error::other("random source unavailable"))?;
    Ok(bytes)
}

pub(super) fn valid_name(name: &str) -> Result<()> {
    let base = name
        .split('.')
        .next()
        .unwrap_or_default()
        .trim_end()
        .to_ascii_uppercase();
    if name.ends_with([' ', '.'])
        || name
            .chars()
            .any(|c| c.is_control() || "<>\"|?*".contains(c))
        || matches!(
            base.as_str(),
            "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$"
        )
        || ["COM", "LPT"].into_iter().any(|prefix| {
            base.strip_prefix(prefix)
                .is_some_and(|n| n.chars().count() == 1 && "0123456789¹²³".contains(n))
        })
    {
        return Err(Error::UnsafePath);
    }
    Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum FileType {
    Directory,
    RegularFile,
    Symlink,
    Other,
}
fn kind(meta: &fs::Metadata) -> FileType {
    if meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
        FileType::Symlink
    } else if meta.is_dir() {
        FileType::Directory
    } else if meta.is_file() {
        FileType::RegularFile
    } else {
        FileType::Other
    }
}

pub(super) struct Entry {
    key: (u64, u64),
    kind: FileType,
    size: u64,
    links: u64,
}
impl Entry {
    pub(super) fn file(f: &File) -> Result<Self> {
        let info = winapi_util::file::information(f)?;
        if info.file_index() == 0 {
            return Err(Error::UnsafePath);
        }
        Ok(Self {
            key: (info.volume_serial_number(), info.file_index()),
            kind: kind(&f.metadata()?),
            size: info.file_size(),
            links: info.number_of_links(),
        })
    }
    pub(super) fn same(&self, other: &Self) -> bool {
        self.key == other.key && self.kind == other.kind
    }
    pub(super) fn is_dir(&self) -> bool {
        self.kind == FileType::Directory
    }
    pub(super) fn single(&self) -> bool {
        self.links == 1
    }
    pub(super) fn size(&self) -> u64 {
        self.size
    }
}

fn handle(path: &Path, guard: bool) -> Result<File> {
    Ok(OpenOptions::new()
        .access_mode(FILE_READ_ATTRIBUTES)
        .custom_flags(FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT)
        .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE | if guard { 0 } else { FILE_SHARE_DELETE })
        .open(path)?)
}
fn directory_handle(path: &Path, guard: bool) -> Result<File> {
    let f = handle(path, guard)?;
    match kind(&f.metadata()?) {
        FileType::Directory => Ok(f),
        FileType::Symlink => Err(Error::UnsafePath),
        _ => Err(Error::NotDirectory),
    }
}

// Resolve a possible short name or a case alias without reading any file body.
fn spelling(parent: &Path, name: &str, target: &Entry, policy: &Config) -> Result<()> {
    policy.allow(name)?;
    if !policy.has_exclusions() {
        return Ok(());
    }
    let mut decision = Err(Error::Conflict);
    for entry in fs::read_dir(parent)? {
        let entry = entry?;
        if entry.file_name() == name {
            return Ok(());
        }
        let name = entry
            .file_name()
            .into_string()
            .map_err(|_| Error::UnsafePath)?;
        if policy.allow(&name).is_ok() && decision.is_ok() {
            continue;
        }
        if target.same(&Entry::file(&handle(&entry.path(), false)?)?)
            && !matches!(decision, Err(Error::Excluded))
        {
            decision = policy.allow(&name);
        }
    }
    decision
}

#[derive(Debug)]
pub(crate) struct Directory {
    path: PathBuf,
    handle: File,
}
impl Directory {
    // These handles prevent ancestor renames and swaps during one operation.
    fn pin(path: &Path, mapping: Option<(usize, &Config)>) -> Result<Vec<File>> {
        if !path.is_absolute() {
            return Err(Error::Outside);
        }
        let mut pinned = Vec::new();
        let mut current = PathBuf::new();
        for (index, part) in path.components().enumerate() {
            match part {
                Component::Prefix(_) => {
                    current.push(part.as_os_str());
                    continue;
                }
                Component::RootDir => current.push(part.as_os_str()),
                Component::Normal(name) => {
                    component(name.to_str().ok_or(Error::UnsafePath)?)?;
                    current.push(name);
                }
                _ => return Err(Error::UnsafePath),
            }
            let f = directory_handle(&current, true)?;
            if let Some((_, policy)) = mapping.filter(|(skip, _)| index >= *skip)
                && let Some(name) = current.file_name().and_then(|s| s.to_str())
            {
                spelling(
                    current.parent().ok_or(Error::UnsafePath)?,
                    name,
                    &Entry::file(&f)?,
                    policy,
                )?;
            }
            pinned.push(f);
        }
        Ok(pinned)
    }
    fn guard(&self) -> Result<Vec<File>> {
        let pins = Self::pin(&self.path, None)?;
        if !self
            .here()?
            .same(&Entry::file(pins.last().ok_or(Error::Conflict)?)?)
        {
            return Err(Error::Conflict);
        }
        Ok(pins)
    }
    fn open_root(path: &Path, mapping: Option<(usize, &Config)>) -> Result<Self> {
        let _pins = Self::pin(path, mapping)?;
        Ok(Self {
            path: path.to_owned(),
            handle: directory_handle(path, false)?,
        })
    }
    pub(crate) fn root(path: &Path) -> Result<Self> {
        Self::open_root(path, None)
    }
    pub(crate) fn mapped(path: &Path, common: &Path, policy: &Config) -> Result<Self> {
        Self::open_root(path, Some((common.components().count(), policy)))
    }
    pub(crate) fn same_directory(&self, other: &Self) -> Result<()> {
        if !self.here()?.same(&other.here()?) {
            return Err(Error::Conflict);
        }
        Ok(())
    }
    pub(super) fn duplicate(&self) -> Result<Self> {
        Ok(Self {
            path: self.path.clone(),
            handle: self.handle.try_clone()?,
        })
    }
    pub(super) fn here(&self) -> Result<Entry> {
        Entry::file(&self.handle)
    }
    pub(crate) fn child(&self, path: &str) -> Result<Self> {
        self.descend(path, None)
    }
    pub(crate) fn checked_child(&self, path: &str, policy: &Config) -> Result<Self> {
        policy.allow(path)?;
        self.descend(path, Some(policy))
    }
    fn descend(&self, path: &str, policy: Option<&Config>) -> Result<Self> {
        let mut pins = self.guard()?;
        let mut current = self.path.clone();
        let mut end = 0;
        for name in path.split('/') {
            component(name)?;
            current.push(name);
            end += name.len();
            let f = directory_handle(&current, true).map_err(|e| match e {
                Error::UnsafePath => Error::NotDirectory.at(&path[..end]),
                _ => e.at(&path[..end]),
            })?;
            if let Some(policy) = policy {
                spelling(
                    current.parent().ok_or(Error::UnsafePath)?,
                    name,
                    &Entry::file(&f)?,
                    policy,
                )?;
            }
            pins.push(f);
            end += 1;
        }
        Ok(Self {
            handle: directory_handle(&current, false)?,
            path: current,
        })
    }
    pub(crate) fn allow_entry(&self, name: &str, policy: &Config) -> Result<()> {
        component(name)?;
        policy.allow(name)?;
        if !policy.has_exclusions() {
            return Ok(());
        }
        let _pins = self.guard()?;
        match handle(&self.path.join(name), false) {
            Ok(f) => spelling(&self.path, name, &Entry::file(&f)?, policy),
            Err(e) if e.missing() => Ok(()),
            Err(e) => Err(e),
        }
    }
    pub(crate) fn entries(&self) -> Result<Vec<OsString>> {
        let _pins = self.guard()?;
        let mut names = fs::read_dir(&self.path)?
            .map(|e| e.map(|e| e.file_name()))
            .collect::<io::Result<Vec<_>>>()?;
        names.sort();
        Ok(names)
    }
    pub(crate) fn is_empty(&self) -> Result<bool> {
        let _pins = self.guard()?;
        Ok(fs::read_dir(&self.path)?.next().transpose()?.is_none())
    }
    pub(crate) fn kind(&self, name: &str) -> Result<FileType> {
        component(name)?;
        let _pins = self.guard()?;
        Ok(kind(&self.path.join(name).symlink_metadata()?))
    }
    pub(super) fn entry(&self, name: &str) -> Result<Entry> {
        component(name)?;
        let _pins = self.guard()?;
        Entry::file(&handle(&self.path.join(name), false)?)
    }
    pub(crate) fn aliases(&self, existing: &str, other: &str) -> Result<bool> {
        let target = self.entry(existing)?;
        match self.entry(other) {
            Ok(info) => Ok(info.same(&target)),
            Err(e) if e.missing() => Ok(false),
            Err(e) => Err(e),
        }
    }
    pub(super) fn open_file(&self, name: &str) -> Result<File> {
        let _pins = self.guard()?;
        self.check_file(name)?;
        let f = OpenOptions::new()
            .read(true)
            .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT)
            .open(self.path.join(name))?;
        if kind(&f.metadata()?) != FileType::RegularFile {
            return Err(Error::NotFile);
        }
        Ok(f)
    }
    pub(super) fn create_file(&self, name: &str, _mode: ModeBits) -> Result<File> {
        component(name)?;
        let _pins = self.guard()?;
        Ok(OpenOptions::new()
            .read(true)
            .write(true)
            .create_new(true)
            .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT)
            .open(self.path.join(name))?)
    }
    pub(super) fn create_dir(&self, name: &str, _mode: ModeBits) -> Result<()> {
        component(name)?;
        let _pins = self.guard()?;
        fs::create_dir(self.path.join(name))?;
        Ok(())
    }
    pub(super) fn remove(&self, name: &str, directory: bool) -> Result<()> {
        component(name)?;
        let _pins = self.guard()?;
        if directory {
            fs::remove_dir(self.path.join(name))?
        } else {
            fs::remove_file(self.path.join(name))?
        }
        Ok(())
    }
    pub(super) fn replace(&self, from: &str, to: &str) -> Result<()> {
        component(from)?;
        component(to)?;
        let _pins = self.guard()?;
        fs::rename(self.path.join(from), self.path.join(to))?;
        Ok(())
    }
    pub(crate) fn rename_new(&self, from: &str, dest: &Self, to: &str) -> Result<()> {
        component(from)?;
        component(to)?;
        let _a = self.guard()?;
        let _b = dest.guard()?;
        rename_exclusive(&self.path.join(from), &dest.path.join(to))
    }
}

// MoveFileExW with no flags fails on both existing targets and volume changes.
// std::fs::rename permits replacement and cannot provide this guarantee.
#[allow(unsafe_code)]
fn rename_exclusive(from: &Path, to: &Path) -> Result<()> {
    fn wide(p: &Path) -> Result<Vec<u16>> {
        let mut units: Vec<u16> = p.as_os_str().encode_wide().collect();
        if units.contains(&0) {
            return Err(Error::UnsafePath);
        }
        units.push(0);
        Ok(units)
    }
    let a = wide(from)?;
    let b = wide(to)?;
    // SAFETY: both paths are live, NUL-terminated UTF-16 buffers without
    // embedded NULs. This synchronous call only reads the buffers.
    if unsafe { MoveFileExW(a.as_ptr(), b.as_ptr(), 0) } == 0 {
        return Err(io::Error::last_os_error().into());
    }
    Ok(())
}

pub(super) fn permissions(meta: &fs::Metadata) -> u32 {
    if meta.permissions().readonly() {
        0o444
    } else {
        0o644
    }
}
pub(super) fn set_mode(file: &File, mode: u32) -> Result<()> {
    if mode & 0o222 == 0 {
        let mut p = file.metadata()?.permissions();
        p.set_readonly(true);
        file.set_permissions(p)?;
    }
    Ok(())
}
pub(super) fn matches(file: &File, bytes: &mut [u8]) -> bool {
    let mut reader = file;
    reader.seek(SeekFrom::Start(0)).is_ok() && reader.read_exact(bytes).is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exclusive_rename_rejects_nul_and_occupied_paths() {
        let parent = std::env::temp_dir().join(format!("wk-exclusive-{}", std::process::id()));
        fs::create_dir(&parent).unwrap();
        let a = parent.join("a");
        let b = parent.join("b");
        fs::write(&a, "original").unwrap();
        fs::write(&b, "untouched").unwrap();
        assert!(rename_exclusive(&a, &b).is_err());
        assert!(rename_exclusive(&a, &parent.join("b\0x")).is_err());
        assert_eq!(fs::read(&a).unwrap(), b"original");
        assert_eq!(fs::read(&b).unwrap(), b"untouched");
        fs::remove_file(&b).unwrap();
        rename_exclusive(&a, &b).unwrap();
        assert!(!a.exists());
        assert_eq!(fs::read(&b).unwrap(), b"original");
        fs::remove_file(b).unwrap();
        fs::remove_dir(parent).unwrap();
    }
    #[test]
    fn windows_device_names_and_alternate_streams_cannot_be_workspace_entries() {
        for name in [
            "nul",
            "LPT1",
            "com¹.txt",
            "PRN.md",
            "log.",
            "aux ",
            "draft:note",
        ] {
            assert!(component(name).is_err(), "{name}");
        }
        for name in ["LPT-1", "community", "log.md", "中文"] {
            assert!(component(name).is_ok(), "{name}");
        }
    }
}
