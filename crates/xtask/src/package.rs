//! Build into private staging first. Validate names, machine types, contents and
//! checksums before exposing a complete release set or accepting CI artifacts.
use super::{
    Command, Path, PathBuf, Result, USAGE, atomic, build, capture, compiler, host, verify,
};
use std::{collections::BTreeSet, fs};
use wk_release::{
    EXECUTABLE_LIMIT, PACKAGE_LIMIT, PLATFORMS, checksum, limited, pack, package_name, stable,
    unpack,
};

fn version(tag: &str) -> Result<&str> {
    if tag == "dev" {
        return Ok(tag);
    }
    tag.strip_prefix('v')
        .filter(|v| stable(v))
        .ok_or_else(|| USAGE.into())
}

fn machine(data: &[u8], os: &str, arch: &str) -> bool {
    let arm = arch == "arm64";
    let matches = |offset: usize, signature: &[u8]| {
        data.get(offset..).is_some_and(|s| s.starts_with(signature))
    };
    match os {
        "windows" if data.starts_with(b"MZ") && data.len() >= 64 => {
            let offset = u32::from_le_bytes([data[60], data[61], data[62], data[63]]) as usize;
            matches(
                offset,
                if arm {
                    b"PE\0\0\x64\xaa"
                } else {
                    b"PE\0\0\x64\x86"
                },
            )
        }
        "linux" => {
            data.starts_with(b"\x7fELF\x02\x01")
                && matches(18, if arm { b"\xb7\0" } else { b"\x3e\0" })
        }
        "darwin" => {
            data.starts_with(b"\xcf\xfa\xed\xfe")
                && matches(
                    4,
                    if arm {
                        b"\x0c\0\0\x01"
                    } else {
                        b"\x07\0\0\x01"
                    },
                )
        }
        _ => false,
    }
}

fn read(path: &Path, limit: u64) -> Result<Vec<u8>> {
    if !path.symlink_metadata()?.is_file() {
        return Err(format!("expected regular file {}", path.display()).into());
    }
    Ok(limited(fs::File::open(path)?, limit)?)
}

pub(crate) fn manifest(tag: &str, dir: &Path, write: bool) -> Result<()> {
    version(tag)?;
    if !dir.symlink_metadata()?.is_dir() {
        return Err("missing release directory".into());
    }
    let mut names = BTreeSet::new();
    let mut sums = String::new();
    for (os, arch, _) in PLATFORMS {
        let name = package_name(tag, os, arch);
        let bytes = read(&dir.join(&name), PACKAGE_LIMIT)?;
        let program = unpack(&bytes, os == "windows")?;
        if !machine(&program, os, arch) {
            return Err(format!("wrong target for {name}").into());
        }
        sums.push_str(&checksum(&bytes, &name));
        sums.push('\n');
        names.insert(name);
    }
    names.insert("SHA256SUMS".into());
    for entry in fs::read_dir(dir)? {
        if !names.contains(
            entry?
                .file_name()
                .to_str()
                .ok_or("unexpected release filename")?,
        ) {
            return Err("unexpected file in release directory".into());
        }
    }
    let path = dir.join("SHA256SUMS");
    if write {
        atomic(&path, sums.as_bytes())?
    }
    if read(&path, 4096)? != sums.as_bytes() {
        return Err("invalid release checksums".into());
    }
    println!("{sums}");
    Ok(())
}

pub(crate) fn run(tag: &str, selected: Option<&String>) -> Result<()> {
    let ver = version(tag)?;
    let rust = compiler()?;
    let native = host(&rust)?;
    let mut jobs = Vec::new();
    for (os, arch, default) in PLATFORMS {
        // Non-Windows hosts can use GNU cross linkers without the Windows SDK.
        let triple = match (os, arch) {
            ("windows", "amd64") if !cfg!(windows) => "x86_64-pc-windows-gnu",
            ("windows", "arm64") if !cfg!(windows) => "aarch64-pc-windows-gnullvm",
            _ => default,
        };
        if selected.is_none_or(|s| *s == triple) {
            jobs.push((os, arch, triple))
        }
    }
    if jobs.is_empty() {
        return Err(USAGE.into());
    }
    let candidate = build(ver, None)?;
    let check_version = |path: &Path| -> Result<()> {
        let out = capture(Command::new(path).arg("version"))?;
        if !out.stderr.is_empty() || String::from_utf8(out.stdout)?.trim() != ver {
            return Err("incorrect package version".into());
        }
        Ok(())
    };
    check_version(&candidate)?;
    verify::run(verify::Options {
        candidate: Some(candidate.clone()),
        ..Default::default()
    })?;
    let dist = PathBuf::from("dist");
    fs::create_dir_all(&dist)?;
    if !dist.symlink_metadata()?.is_dir() {
        return Err("invalid dist directory".into());
    }
    let out = dist.join(tag);
    let stage = tempfile::Builder::new()
        .prefix(".wk-package-")
        .tempdir_in(&dist)?;
    let mut built = Vec::new();
    for (os, arch, triple) in jobs {
        let path = if native == triple {
            candidate.clone()
        } else {
            build(ver, Some(triple))?
        };
        let data = read(&path, EXECUTABLE_LIMIT)?;
        if !machine(&data, os, arch) {
            return Err(format!("unexpected executable for {triple}").into());
        }
        if native == triple {
            check_version(&path)?;
        }
        let bytes = pack(&data, os == "windows")?;
        if unpack(&bytes, os == "windows")? != data {
            return Err("package round trip failed".into());
        }
        let name = package_name(tag, os, arch);
        fs::write(stage.path().join(&name), bytes)?;
        built.push(name);
    }
    if selected.is_none() {
        manifest(tag, stage.path(), true)?;
        built.push("SHA256SUMS".into());
    }
    if !out.try_exists()? {
        fs::rename(stage.path(), &out)?;
    } else {
        if !out.symlink_metadata()?.is_dir() {
            return Err("invalid output directory".into());
        }
        if tag != "dev"
            && built
                .iter()
                .any(|name| out.join(name).symlink_metadata().is_ok())
        {
            return Err("existing release files will not be replaced".into());
        }
        for name in built {
            atomic(&out.join(&name), &fs::read(stage.path().join(&name))?)?;
        }
    }
    if selected.is_none() {
        manifest(tag, &out, false)?;
    }
    println!("created {}", out.display());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn tags_and_machine_types_are_checked_before_publish() {
        assert_eq!(version("v1.2.3").unwrap(), "1.2.3");
        assert_eq!(version("dev").unwrap(), "dev");
        for bad in [
            "v01.0.0",
            "v1.2",
            "1.2.3",
            "dev/../stable",
            "v1.0.0\n",
            "v0.1.1-rc1",
        ] {
            assert!(version(bad).is_err())
        }
        assert!(machine(b"\xcf\xfa\xed\xfe\x0c\0\0\x01", "darwin", "arm64"));
        assert!(!machine(b"\xcf\xfa\xed\xfe\x0c\0\0\x01", "darwin", "amd64"));
        assert!(!machine(b"MZ", "windows", "amd64"));
    }
    #[test]
    fn manifest_needs_all_six_correct_archives_and_rejects_tampering() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path();
        for (os, arch, _) in PLATFORMS {
            assert!(manifest("dev", dir, true).is_err());
            let mut data = vec![0; 128];
            let arm = arch == "arm64";
            match os {
                "darwin" => data[..8].copy_from_slice(if arm {
                    b"\xcf\xfa\xed\xfe\x0c\0\0\x01"
                } else {
                    b"\xcf\xfa\xed\xfe\x07\0\0\x01"
                }),
                "linux" => {
                    data[..6].copy_from_slice(b"\x7fELF\x02\x01");
                    data[18] = if arm { 183 } else { 62 };
                }
                _ => {
                    data[..2].copy_from_slice(b"MZ");
                    data[60] = 64;
                    data[64..70].copy_from_slice(if arm {
                        b"PE\0\0\x64\xaa"
                    } else {
                        b"PE\0\0\x64\x86"
                    });
                }
            }
            fs::write(
                dir.join(package_name("dev", os, arch)),
                pack(&data, os == "windows").unwrap(),
            )
            .unwrap();
        }
        manifest("dev", dir, true).unwrap();
        manifest("dev", dir, false).unwrap();
        let sums = fs::read_to_string(dir.join("SHA256SUMS")).unwrap();
        assert_eq!(sums.lines().count(), 6);
        fs::write(dir.join("SHA256SUMS"), "modified").unwrap();
        assert!(manifest("dev", dir, false).is_err());
        fs::write(dir.join("extra"), "other").unwrap();
        assert!(manifest("dev", dir, true).is_err());
        fs::remove_file(dir.join("extra")).unwrap();
        fs::copy(
            dir.join("wk-dev-linux-amd64.tar.gz"),
            dir.join("wk-dev-linux-arm64.tar.gz"),
        )
        .unwrap();
        assert!(manifest("dev", dir, true).is_err());
    }
}
