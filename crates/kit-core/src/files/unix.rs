//! Unix file boundary. Open each name under its pinned parent with O_NOFOLLOW.
use super::{Config, Error, Result, component};
pub(crate) use rustix::fs::FileType;
use rustix::fs::{self, AtFlags, Mode, OFlags};
use std::{
    fs::File,
    io::Read,
    path::{Component, Path},
};

const DIRECTORY: OFlags = OFlags::RDONLY
    .union(OFlags::DIRECTORY)
    .union(OFlags::NOFOLLOW)
    .union(OFlags::CLOEXEC);

#[derive(Debug)]
pub(crate) struct Directory(File);

pub(crate) fn random_bytes<const N: usize>() -> Result<[u8; N]> {
    let mut bytes = [0; N];
    File::open("/dev/urandom")?.read_exact(&mut bytes)?;
    Ok(bytes)
}

fn same(left: &fs::Stat, right: &fs::Stat) -> bool {
    left.st_dev == right.st_dev && left.st_ino == right.st_ino
}
impl Directory {
    pub(crate) fn root(path: &Path) -> Result<Self> {
        Self::open_root(path, None)
    }

    pub(crate) fn mapped(path: &Path, common: &Path, policy: &Config) -> Result<Self> {
        Self::open_root(path, Some((common.components().count(), policy)))
    }

    fn open_root(path: &Path, mapping: Option<(usize, &Config)>) -> Result<Self> {
        let mut fd = fs::open("/", DIRECTORY, Mode::empty())?;
        for (index, part) in path.components().enumerate() {
            match part {
                Component::RootDir => continue,
                Component::Normal(name) => {
                    fd = fs::openat(&fd, name, DIRECTORY, Mode::empty()).map_err(|e| {
                        use rustix::io::Errno;
                        if matches!(e, Errno::NOTDIR | Errno::LOOP)
                            && fs::statat(&fd, name, AtFlags::SYMLINK_NOFOLLOW).is_ok_and(|st| {
                                FileType::from_raw_mode(st.st_mode) == FileType::Symlink
                            })
                        {
                            Error::UnsafePath
                        } else {
                            e.into()
                        }
                    })?;
                    if let Some((_, policy)) =
                        mapping.filter(|(n, p)| index >= *n && p.has_exclusions())
                    {
                        Self::check_spelling(&fd, policy)?;
                    }
                }
                _ => return Err(Error::UnsafePath),
            }
        }
        Ok(Self(fd.into()))
    }
    pub(crate) fn same_directory(&self, other: &Self) -> Result<()> {
        if !same(&fs::fstat(&self.0)?, &fs::fstat(&other.0)?) {
            return Err(Error::Conflict);
        }
        Ok(())
    }
    pub(crate) fn child(&self, path: &str) -> Result<Self> {
        self.descend(path, None)
    }

    pub(crate) fn checked_child(&self, path: &str, policy: &Config) -> Result<Self> {
        policy.allow(path)?;
        self.descend(path, Some(policy))
    }

    fn descend(&self, path: &str, policy: Option<&Config>) -> Result<Self> {
        let mut fd = self.0.try_clone()?;
        let mut end = 0;
        for name in path.split('/') {
            component(name)?;
            end += name.len();
            fd = fs::openat(fd, name, DIRECTORY, Mode::empty())
                .map_err(|e| {
                    use rustix::io::Errno;
                    let reason = match e {
                        Errno::NOTDIR | Errno::LOOP => Error::NotDirectory,
                        _ => e.into(),
                    };
                    // Preserve the failing ancestor, even when the leaf never existed.
                    reason.at(&path[..end])
                })?
                .into();
            if let Some(policy) = policy.filter(|p| p.has_exclusions()) {
                Self::check_spelling(&fd, policy)?;
            }
            end += 1;
        }
        Ok(Self(fd))
    }

    // A pinned directory has a single parent name. Ask the kernel for that
    // name instead of listing the caller's sibling tasks or folding the glob.
    fn check_spelling(fd: &impl std::os::fd::AsFd, policy: &Config) -> Result<()> {
        #[cfg(target_os = "macos")]
        let path = {
            use std::os::unix::ffi::OsStrExt;
            let name = fs::getpath(fd)?;
            std::path::PathBuf::from(std::ffi::OsStr::from_bytes(name.as_bytes()))
        };
        #[cfg(target_os = "linux")]
        let path = {
            use std::os::fd::AsRawFd;
            std::fs::read_link(format!("/proc/self/fd/{}", fd.as_fd().as_raw_fd()))
                .map_err(|_| Error::Conflict)?
        };
        policy.allow(
            path.file_name()
                .and_then(|n| n.to_str())
                .ok_or(Error::UnsafePath)?,
        )
    }

    // Authorize the leaf *before* opening it. Only inspect names and inode
    // numbers in this directory. An exact directory entry wins even if a
    // different spelling on a case-sensitive volume refers to a hard link.
    pub(crate) fn allow_entry(&self, name: &str, policy: &Config) -> Result<()> {
        component(name)?;
        policy.allow(name)?;
        if !policy.has_exclusions() {
            return Ok(());
        }
        let target = match fs::statat(&self.0, name, AtFlags::SYMLINK_NOFOLLOW) {
            Ok(target) => target,
            Err(rustix::io::Errno::NOENT) => return Ok(()),
            Err(e) => return Err(e.into()),
        };
        let mut result = Err(Error::Conflict);
        for entry in fs::Dir::read_from(&self.0)? {
            let entry = entry?;
            let bytes = entry.file_name().to_bytes();
            if bytes == name.as_bytes() {
                return Ok(());
            }
            if entry.ino() == target.st_ino && !matches!(bytes, b"." | b"..") {
                let actual = std::str::from_utf8(bytes).map_err(|_| Error::UnsafePath)?;
                if !matches!(result, Err(Error::Excluded)) {
                    result = policy.allow(actual);
                }
            }
        }
        result
    }

    pub(crate) fn is_empty(&self) -> Result<bool> {
        for entry in fs::Dir::read_from(&self.0)? {
            if !matches!(entry?.file_name().to_bytes(), b"." | b"..") {
                return Ok(false);
            }
        }
        Ok(true)
    }
    pub(crate) fn entries(&self) -> Result<Vec<std::ffi::OsString>> {
        use std::os::unix::ffi::OsStrExt;
        let mut names = Vec::new();
        for entry in fs::Dir::read_from(&self.0)? {
            let entry = entry?;
            let name = entry.file_name().to_bytes();
            if name != b"." && name != b".." {
                names.push(std::ffi::OsStr::from_bytes(name).to_owned());
            }
        }
        names.sort();
        Ok(names)
    }
    pub(crate) fn kind(&self, name: &str) -> Result<FileType> {
        // Directory enumeration can encounter non-portable IDs. Inspect the
        // entry itself without traversing it, then report the invalid ID.
        if name.is_empty() || matches!(name, "." | "..") || name.contains('/') {
            return Err(Error::UnsafePath);
        }
        let meta = fs::statat(&self.0, name, AtFlags::SYMLINK_NOFOLLOW)?;
        Ok(FileType::from_raw_mode(meta.st_mode))
    }
    /// Check two single-component spellings against an existing entry. A
    /// read-only preview can use a known marker without writing probe files.
    pub(crate) fn aliases(&self, existing: &str, other: &str) -> Result<bool> {
        component(existing)?;
        component(other)?;
        let stat = |name: &str| fs::statat(&self.0, name, AtFlags::SYMLINK_NOFOLLOW);
        let original = stat(existing)?;
        match stat(other) {
            Ok(other) => Ok(same(&original, &other)),
            Err(rustix::io::Errno::NOENT) => Ok(false),
            Err(e) => Err(e.into()),
        }
    }
    pub(super) fn open_file(&self, name: &str) -> Result<File> {
        self.check_file(name)?;
        let flags = OFlags::RDONLY | OFlags::CLOEXEC | OFlags::NOFOLLOW | OFlags::NONBLOCK;
        let file: File = fs::openat(&self.0, name, flags, Mode::empty())?.into();
        if !file.metadata()?.is_file() {
            return Err(Error::NotFile);
        }
        Ok(file)
    }
    pub(crate) fn rename_new(
        &self,
        name: &str,
        destination: &Directory,
        target: &str,
    ) -> Result<()> {
        component(name)?;
        component(target)?;
        fs::renameat_with(
            &self.0,
            name,
            &destination.0,
            target,
            fs::RenameFlags::NOREPLACE,
        )?;
        Ok(())
    }
}

pub(super) type ModeBits = fs::RawMode;
pub(super) struct Entry(fs::Stat);
impl Entry {
    pub(super) fn file(file: &File) -> Result<Self> {
        Ok(Self(fs::fstat(file)?))
    }
    pub(super) fn same(&self, other: &Self) -> bool {
        same(&self.0, &other.0)
    }
    pub(super) fn is_dir(&self) -> bool {
        FileType::from_raw_mode(self.0.st_mode) == FileType::Directory
    }
    pub(super) fn single(&self) -> bool {
        self.0.st_nlink == 1
    }
    pub(super) fn size(&self) -> i64 {
        self.0.st_size
    }
}
pub(super) fn permissions(meta: &std::fs::Metadata) -> u32 {
    use std::os::unix::fs::PermissionsExt;
    meta.permissions().mode() & 0o777
}
pub(super) fn set_mode(file: &File, mode: u32) -> Result<()> {
    use std::os::unix::fs::PermissionsExt;
    file.set_permissions(std::fs::Permissions::from_mode(mode))?;
    Ok(())
}
pub(super) fn matches(file: &File, bytes: &mut [u8]) -> bool {
    use std::os::unix::fs::FileExt;
    file.read_exact_at(bytes, 0).is_ok()
}
impl Directory {
    pub(super) fn duplicate(&self) -> Result<Self> {
        Ok(Self(self.0.try_clone()?))
    }
    pub(super) fn here(&self) -> Result<Entry> {
        Entry::file(&self.0)
    }
    pub(super) fn entry(&self, name: &str) -> Result<Entry> {
        Ok(Entry(fs::statat(&self.0, name, AtFlags::SYMLINK_NOFOLLOW)?))
    }
    pub(super) fn create_file(&self, name: &str, mode: ModeBits) -> Result<File> {
        let flags =
            OFlags::RDWR | OFlags::CREATE | OFlags::EXCL | OFlags::CLOEXEC | OFlags::NOFOLLOW;
        Ok(fs::openat(&self.0, name, flags, Mode::from_raw_mode(mode))?.into())
    }
    pub(super) fn create_dir(&self, name: &str, mode: ModeBits) -> Result<()> {
        fs::mkdirat(&self.0, name, Mode::from_raw_mode(mode))?;
        Ok(())
    }
    pub(super) fn remove(&self, name: &str, directory: bool) -> Result<()> {
        let flags = if directory {
            AtFlags::REMOVEDIR
        } else {
            AtFlags::empty()
        };
        fs::unlinkat(&self.0, name, flags)?;
        Ok(())
    }
    pub(super) fn replace(&self, from: &str, to: &str) -> Result<()> {
        fs::renameat(&self.0, from, &self.0, to)?;
        Ok(())
    }
}
