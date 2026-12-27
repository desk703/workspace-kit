//! Filesystem fixtures shared by the library and executable tests.
#[cfg(unix)]
pub use std::os::unix::fs::symlink;
use std::{fs, io, path::Path};
#[cfg(windows)]
pub fn symlink(target: impl AsRef<Path>, name: impl AsRef<Path>) -> io::Result<()> {
    use std::os::windows::fs::{symlink_dir, symlink_file};
    if name.as_ref().parent().unwrap().join(&target).is_dir() {
        symlink_dir(target, name)
    } else {
        symlink_file(target, name)
    }
}

pub fn private_directory(path: &Path) -> io::Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        fs::DirBuilder::new().mode(0o700).create(path)
    }
    #[cfg(windows)]
    {
        fs::create_dir(path)
    }
}
#[cfg(unix)]
pub fn mode(info: &fs::Metadata) -> u32 {
    use std::os::unix::fs::MetadataExt;
    info.mode()
}
#[cfg(windows)]
pub fn mode(info: &fs::Metadata) -> u32 {
    use std::os::windows::fs::MetadataExt;
    info.file_attributes()
}
#[cfg(unix)]
pub fn identity(path: &Path) -> (u64, u64) {
    use std::os::unix::fs::MetadataExt;
    let info = path.symlink_metadata().unwrap();
    (info.dev(), info.ino())
}
#[cfg(windows)]
pub fn identity(path: &Path) -> (u64, u64) {
    use std::os::windows::fs::OpenOptionsExt;
    // Open the entry itself, including a broken link or a directory.
    let f = fs::OpenOptions::new()
        .access_mode(0x80)
        .custom_flags(0x0200_0000 | 0x0020_0000)
        .open(path)
        .unwrap();
    let info = winapi_util::file::information(&f).unwrap();
    (info.volume_serial_number(), info.file_index())
}
