//! Only swap a verified program in the directory of the original executable.
use super::{Duration, Failure, Instant, PathBuf, Result};
use same_file::Handle;
#[cfg(unix)]
use std::os::unix::fs::PermissionsExt;
use std::{
    fs,
    io::{Read, Seek, Write},
    path::Path,
    process::{Command, Stdio},
};

struct Lock(PathBuf, Handle);
impl Lock {
    fn acquire(program: &Path) -> Result<Self> {
        let mut name = program.as_os_str().to_owned();
        name.push(".update.lock");
        let lock = PathBuf::from(name);
        fs::create_dir(&lock)?;
        let handle = Handle::from_path(&lock)?;
        Ok(Self(lock, handle))
    }
    fn held(&self) -> bool {
        self.0.symlink_metadata().is_ok_and(|m| m.is_dir())
            && Handle::from_path(&self.0).is_ok_and(|h| h == self.1)
    }
}
impl Drop for Lock {
    fn drop(&mut self) {
        if self.held() {
            let _ = fs::remove_dir(&self.0);
        }
    }
}

pub(super) struct Original {
    path: PathBuf,
    handle: Handle,
    permissions: fs::Permissions,
}
impl Original {
    pub(super) fn open(path: PathBuf) -> Result<Self> {
        let path = path.canonicalize()?;
        let handle = Handle::from_path(&path)?;
        let meta = handle.as_file().metadata()?;
        if !meta.is_file() {
            return Err(Failure::Changed);
        }
        Ok(Self {
            path,
            handle,
            permissions: meta.permissions(),
        })
    }
    fn unchanged(&self) -> bool {
        self.path.symlink_metadata().is_ok_and(|m| m.is_file())
            && Handle::from_path(&self.path).is_ok_and(|h| h == self.handle)
    }
    pub(super) fn replace(self, binary: &[u8], current: &str, next: &str) -> Result<()> {
        let parent = self.path.parent().ok_or(Failure::Changed)?;
        let dir = tempfile::Builder::new()
            .prefix(".wk-upgrade-")
            .tempdir_in(parent)?;
        #[cfg(unix)]
        fs::set_permissions(dir.path(), fs::Permissions::from_mode(0o700))?;
        let staged = dir.path().join("wk.exe");
        {
            let mut f = fs::File::create_new(&staged)?;
            f.write_all(binary)?;
            f.sync_all()?;
            #[cfg(unix)]
            f.set_permissions(fs::Permissions::from_mode(0o700))?;
        }
        let candidate = Self::open(staged.clone())?;
        verify(&staged, next)?;
        #[cfg(unix)]
        let permissions = fs::Permissions::from_mode(self.permissions.mode() & 0o777);
        #[cfg(not(unix))]
        let permissions = self.permissions.clone();
        fs::set_permissions(&staged, permissions)?;
        let lock = Lock::acquire(&self.path)?;
        if !self.unchanged() {
            return Err(Failure::Changed);
        }
        verify(&self.path, current)?;
        if !self.unchanged() || !candidate.unchanged() || !lock.held() {
            return Err(Failure::Changed);
        }
        #[cfg(not(windows))]
        fs::rename(staged, &self.path)?;
        #[cfg(windows)]
        {
            // An executing PE image must first be moved aside. Keep the backup
            // if the second rename fails and the original cannot be restored.
            let backup = dir.path().join("previous.exe");
            fs::rename(&self.path, &backup)?;
            if let Err(e) = fs::rename(staged, &self.path) {
                if let Err(restore) = fs::rename(&backup, &self.path) {
                    let _ = dir.keep();
                    return Err(Failure::Restore(backup, restore));
                }
                return Err(e.into());
            }
        }
        Ok(())
    }
}

pub(super) fn verify(path: &Path, want: &str) -> Result<()> {
    let fail = || Failure::Verification(want.into());
    let mut output = tempfile::tempfile()?;
    let mut child = Command::new(path)
        .env("WK_LANG", "en")
        .current_dir(path.parent().ok_or_else(fail)?)
        .arg("version")
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .stdout(output.try_clone()?)
        .spawn()
        .map_err(|_| fail())?;
    // Read at most one small version line, and never wait on a full pipe.
    let start = Instant::now();
    let mut text = String::new();
    loop {
        match child.try_wait() {
            Ok(Some(status)) if status.success() => {
                output.rewind()?;
                let mut out = output.take(1024);
                out.read_to_string(&mut text).map_err(|_| fail())?;
                if out.limit() != 0 && text.trim() == want {
                    return Ok(());
                }
                return Err(fail());
            }
            Ok(None) if start.elapsed() < Duration::from_secs(5) => {
                std::thread::sleep(Duration::from_millis(10))
            }
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(fail());
            }
        }
    }
}
