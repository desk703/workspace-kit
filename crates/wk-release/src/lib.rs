//! Stable release names and bounded, in-memory archives shared by the CLI and packager.
#![forbid(unsafe_code)]
use flate2::{Compression, read::MultiGzDecoder, write::GzEncoder};
use sha2::{Digest, Sha256};
use std::{
    cmp::Ordering,
    io::{self, Cursor, Read, Write},
};
use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

pub const PACKAGE_LIMIT: u64 = 32 << 20;
pub const EXECUTABLE_LIMIT: u64 = 64 << 20;
pub const PLATFORMS: [(&str, &str, &str); 6] = [
    ("darwin", "amd64", "x86_64-apple-darwin"),
    ("darwin", "arm64", "aarch64-apple-darwin"),
    ("linux", "amd64", "x86_64-unknown-linux-gnu"),
    ("linux", "arm64", "aarch64-unknown-linux-gnu"),
    ("windows", "amd64", "x86_64-pc-windows-msvc"),
    ("windows", "arm64", "aarch64-pc-windows-msvc"),
];

pub fn stable(version: &str) -> bool {
    let mut parts = version.split('.');
    (0..3).all(|_| {
        parts.next().is_some_and(|n| {
            !n.is_empty()
                && (n == "0" || !n.starts_with('0'))
                && n.bytes().all(|b| b.is_ascii_digit())
        })
    }) && parts.next().is_none()
}

/// Compare validated decimal components without truncating long version numbers.
pub fn compare(a: &str, b: &str) -> Option<Ordering> {
    if !stable(a) || !stable(b) {
        return None;
    }
    fn parts(s: &str) -> impl Iterator<Item = (usize, &str)> {
        s.split('.').map(|n| (n.len(), n))
    }
    Some(parts(a).cmp(parts(b)))
}

pub fn package_name(tag: &str, platform: &str, arch: &str) -> String {
    let ext = if platform == "windows" {
        "zip"
    } else {
        "tar.gz"
    };
    format!("wk-{tag}-{platform}-{arch}.{ext}")
}

pub fn checksum(package: &[u8], name: &str) -> String {
    format!("{:x}  {name}", Sha256::digest(package))
}

pub fn limited(reader: impl Read, limit: u64) -> io::Result<Vec<u8>> {
    let mut data = Vec::new();
    reader
        .take(limit.saturating_add(1))
        .read_to_end(&mut data)?;
    if data.len() as u64 > limit {
        return Err(io::ErrorKind::FileTooLarge.into());
    }
    Ok(data)
}

fn invalid() -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, "expected one wk executable")
}

/// No archive path or permission is ever applied to the host filesystem.
pub fn unpack(archive: &[u8], windows: bool) -> io::Result<Vec<u8>> {
    if archive.len() as u64 > PACKAGE_LIMIT {
        return Err(io::ErrorKind::FileTooLarge.into());
    }
    let result = if windows {
        let mut zip = ZipArchive::new(Cursor::new(archive))?;
        if zip.len() != 1 {
            return Err(invalid());
        }
        let f = zip.by_index(0)?;
        if f.name_raw() != b"wk.exe"
            || !f.is_file()
            || f.unix_mode()
                .is_some_and(|m| !matches!(m & 0o170000, 0 | 0o100000))
        {
            return Err(invalid());
        }
        let size = f.size();
        let data = limited(f, EXECUTABLE_LIMIT)?;
        if data.len() as u64 != size {
            return Err(invalid());
        }
        data
    } else {
        // Raw headers prevent extension records from allocating based on a
        // declared length. Finish the stream to verify the gzip trailer too.
        let mut tar =
            tar::Archive::new(MultiGzDecoder::new(archive).take(EXECUTABLE_LIMIT + (1 << 20)));
        let mut entries = tar.entries()?.raw(true);
        let first = entries.next().ok_or_else(invalid)??;
        if first.path_bytes().as_ref() != b"wk" || !first.header().entry_type().is_file() {
            return Err(invalid());
        }
        let size = first.size();
        let data = limited(first, EXECUTABLE_LIMIT)?;
        if data.len() as u64 != size || entries.next().is_some() {
            return Err(invalid());
        }
        let mut gz = tar.into_inner();
        let mut buf = [0; 8192];
        loop {
            let n = gz.read(&mut buf)?;
            if n == 0 {
                break;
            }
            if buf[..n].iter().any(|&b| b != 0) {
                return Err(invalid());
            }
        }
        if gz.limit() == 0 {
            return Err(invalid());
        }
        data
    };
    if result.is_empty() {
        return Err(invalid());
    }
    Ok(result)
}

pub fn pack(exe: &[u8], windows: bool) -> io::Result<Vec<u8>> {
    if exe.is_empty() || exe.len() as u64 > EXECUTABLE_LIMIT {
        return Err(invalid());
    }
    let package = if windows {
        let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
        writer.start_file(
            "wk.exe",
            SimpleFileOptions::default().unix_permissions(0o755),
        )?;
        writer.write_all(exe)?;
        writer.finish()?.into_inner()
    } else {
        let mut tar = tar::Builder::new(GzEncoder::new(Vec::new(), Compression::default()));
        let mut head = tar::Header::new_ustar();
        head.set_mode(0o755);
        head.set_size(exe.len() as u64);
        head.set_cksum();
        tar.append_data(&mut head, "wk", exe)?;
        tar.into_inner()?.finish()?
    };
    if package.len() as u64 > PACKAGE_LIMIT {
        return Err(io::ErrorKind::FileTooLarge.into());
    }
    Ok(package)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stable_numeric_versions_avoid_padding_suffixes_and_overflow() {
        for value in [
            "dev", "v1.0.0", "", "1.2.3-rc", "0.2", "1.0.0.0", "01.0.0", "1.1.00", " .0.1", "1..3",
            "1.2.3\n",
        ] {
            assert!(!stable(value), "{value}");
        }
        assert_eq!(compare("1.10.0", "1.9.99"), Some(Ordering::Greater));
        assert_eq!(
            compare("999999999999999999999999999.0.0", "2.0.0"),
            Some(Ordering::Greater)
        );
    }
    #[test]
    fn six_named_archives_round_trip_with_fixed_hash_format() {
        for (platform, arch, _) in PLATFORMS {
            let name = package_name("v1.2.3", platform, arch);
            let windows = platform == "windows";
            let data = pack(b"contents", windows).unwrap();
            assert_eq!(unpack(&data, windows).unwrap(), b"contents");
            assert!(unpack(&data, !windows).is_err());
            assert!(unpack(&data[..data.len() - 8], windows).is_err());
            assert_eq!(
                checksum(b"abc", &name),
                format!("ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad  {name}")
            );
        }
        assert!(limited(&b"abcd"[..], 3).is_err());
    }
    #[test]
    fn unexpected_paths_extra_files_and_links_are_never_extracted() {
        for paths in [&["../wk"][..], &["wrong"], &["wk", "extra"], &["wk", "wk"]] {
            let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
            let mut tar = tar::Builder::new(GzEncoder::new(Vec::new(), Compression::fast()));
            for (i, path) in paths.iter().enumerate() {
                let mut head = tar::Header::new_ustar();
                head.as_mut_bytes()[..path.len()].copy_from_slice(path.as_bytes());
                head.set_size(1);
                head.set_cksum();
                tar.append(&head, &b"x"[..]).unwrap();
                if i == 0 || *path != "wk" {
                    zip.start_file(format!("{path}.exe"), SimpleFileOptions::default())
                        .unwrap();
                    zip.write_all(b"x").unwrap();
                }
            }
            assert!(unpack(&tar.into_inner().unwrap().finish().unwrap(), false).is_err());
            if paths != ["wk", "wk"] {
                assert!(unpack(&zip.finish().unwrap().into_inner(), true).is_err())
            }
        }
        let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
        zip.add_symlink("wk.exe", "other", SimpleFileOptions::default())
            .unwrap();
        assert!(unpack(&zip.finish().unwrap().into_inner(), true).is_err());
        let mut tar = tar::Builder::new(GzEncoder::new(Vec::new(), Compression::fast()));
        let mut h = tar::Header::new_gnu();
        h.set_entry_type(tar::EntryType::Symlink);
        h.set_size(0);
        tar.append_link(&mut h, "wk", "other").unwrap();
        assert!(unpack(&tar.into_inner().unwrap().finish().unwrap(), false).is_err());
    }
}
