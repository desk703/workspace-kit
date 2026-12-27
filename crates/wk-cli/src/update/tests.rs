use super::*;
use std::{fs, path::Path, process::Command};
use wk_release::pack;

#[test]
fn release_policy_is_offline_for_development_and_never_downgrades() {
    for (tag, check, available, major) in [
        ("v1.10.0", true, true, false),
        ("v1.8.99", false, false, false),
        ("v1.9.0", false, false, false),
        ("v2.0.0", true, true, true),
        ("", true, false, false),
    ] {
        let report = run(
            "1.9.0",
            check,
            false,
            |url, limit, time| {
                assert_eq!(
                    url,
                    "https://api.github.com/repos/desk703/workspace-kit/releases/latest"
                );
                assert_eq!(limit, 1 << 20);
                assert_eq!(time, Duration::from_secs(5));
                Ok((!tag.is_empty()).then(|| format!(r#"{{"tag_name":"{tag}"}}"#).into_bytes()))
            },
            || panic!("no installation"),
        )
        .unwrap();
        assert_eq!(report.current, "1.9.0");
        assert_eq!(report.latest.as_deref(), tag.strip_prefix('v'));
        assert_eq!(
            (report.available, report.major, report.updated),
            (available, major, false)
        );
        if major {
            for lang in [Language::Chinese, Language::English] {
                assert!(report.render(lang, false).contains("wk update --major"))
            }
        }
    }
    let err = run(
        "1.9.0",
        false,
        false,
        |_, _, _| Ok(Some(br#"{"tag_name":"v2.0.0"}"#.to_vec())),
        || panic!(),
    )
    .unwrap_err();
    assert!(matches!(err,Failure::Major(v) if v=="2.0.0"));
    for bad in [
        r#"{"tag_name":"v1.10.0-rc1"}"#,
        r#"{"tag_name":"v01.10.0"}"#,
        r#"{"tag_name":"1.10.0"}"#,
        r#"{"tag_name":"v1.10.0","draft":true}"#,
        r#"{"tag_name":"v1.10.0","prerelease":true}"#,
        "malformed",
    ] {
        assert!(matches!(
            run(
                "1.9.0",
                true,
                false,
                |_, _, _| Ok(Some(bad.as_bytes().to_vec())),
                || panic!()
            ),
            Err(Failure::Invalid)
        ));
    }
    for (version, check, success) in [
        ("dev", true, true),
        ("dev", false, false),
        ("1.2.3-rc", true, false),
    ] {
        let report = run(
            version,
            check,
            false,
            |_, _, _| panic!("no network"),
            || panic!(),
        );
        assert_eq!(report.is_ok(), success);
    }
}

// Build two real versioned binaries into a disposable target, with the same
// lockfile as the release. Only the temporary copy may be replaced.
fn build(dir: &Path, version: &str) -> PathBuf {
    let result = Command::new(env!("CARGO"))
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .env("WK_VERSION", version)
        .env("CARGO_PROFILE_DEV_DEBUG", "0")
        .env("CARGO_INCREMENTAL", "0")
        .args([
            "build",
            "--offline",
            "--locked",
            "--bin",
            "wk",
            "--target-dir",
        ])
        .arg(dir)
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    dir.join("debug")
        .join(if cfg!(windows) { "wk.exe" } else { "wk" })
}

#[test]
fn verified_install_checks_manifest_identity_lock_and_actual_executable_versions() {
    let root = tempfile::tempdir().unwrap();
    let dir = root.path().join("install");
    fs::create_dir(&dir).unwrap();
    let target = root.path().join("target");
    let path = dir.join(if cfg!(windows) { "wk.exe" } else { "wk" });
    fs::copy(build(&target, "1.0.0"), &path).unwrap();
    let old = fs::read(&path).unwrap();
    let next = fs::read(build(&target, "1.1.0")).unwrap();
    let (os, arch) = platform().unwrap();
    let package = pack(&next, cfg!(windows)).unwrap();
    let name = package_name("v1.1.0", os, arch);
    let sums = format!("{}\n", checksum(&package, &name));
    let install = |asset: Option<&[u8]>, manifest: Option<&[u8]>| {
        let base = "https://github.com/desk703/workspace-kit/releases/download/v1.1.0";
        run(
            "1.0.0",
            false,
            false,
            |url, limit, time| {
                if url == LATEST {
                    return Ok(Some(br#"{"tag_name":"v1.1.0"}"#.to_vec()));
                }
                assert!(time <= Duration::from_secs(60));
                if url == format!("{base}/SHA256SUMS") {
                    assert_eq!(limit, 4096);
                    return Ok(manifest.map(<[u8]>::to_vec));
                }
                assert_eq!(url, format!("{base}/{name}"));
                assert_eq!(limit, 32 << 20);
                Ok(asset.map(<[u8]>::to_vec))
            },
            || Ok(path.clone()),
        )
    };
    let intact = || {
        assert!(fs::read(&path).unwrap() == old);
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 1);
    };
    let asset = Some(package.as_slice());
    let manifest = Some(sums.as_bytes());
    for (file, checksum) in [
        (None, manifest),
        (Some(&b"bad"[..]), manifest),
        (asset, None),
        (asset, Some(&b""[..])),
        (asset, Some(format!("{:064x}  {name}\n", 0).as_bytes())),
        (
            asset,
            Some(checksum(&package, "wk-v1.1.0-other.tar.gz").as_bytes()),
        ),
    ] {
        assert!(install(file, checksum).is_err());
        intact();
    }
    let replace = |data: &[u8]| {
        install::Original::open(path.clone())
            .unwrap()
            .replace(data, "1.0.0", "1.1.0")
    };
    assert!(matches!(replace(&old), Err(Failure::Verification(_))));
    intact();
    let lock = dir.join(if cfg!(windows) {
        "wk.exe.update.lock"
    } else {
        "wk.update.lock"
    });
    fs::create_dir(&lock).unwrap();
    assert!(replace(&next).is_err());
    fs::remove_dir(&lock).unwrap();
    intact();
    let original = install::Original::open(path.clone()).unwrap();
    fs::rename(&path, dir.join("first")).unwrap();
    fs::copy(dir.join("first"), &path).unwrap();
    assert!(matches!(
        original.replace(&next, "1.0.0", "1.1.0"),
        Err(Failure::Changed)
    ));
    fs::remove_file(dir.join("first")).unwrap();
    intact();
    install::verify(&path, "1.0.0").unwrap();
    let report = install(asset, manifest).unwrap();
    assert!(report.updated && report.available && !report.major);
    assert_eq!(report.latest.as_deref(), Some("1.1.0"));
    install::verify(&path, "1.1.0").unwrap();
    assert!(fs::read(&path).unwrap() == next);
    assert_eq!(fs::read_dir(&dir).unwrap().count(), 1);
}
