//! This is the only network entry point. Workspace paths and configuration
//! are never inputs to a release request.
mod install;
#[cfg(test)]
mod tests;

use crate::{Language, Options, VERSION};
use serde::{Deserialize, Serialize};
use std::{
    cmp::Ordering,
    io,
    path::PathBuf,
    time::{Duration, Instant},
};
use wk_release::{PACKAGE_LIMIT, checksum, compare, limited, package_name, stable, unpack};

const LATEST: &str = "https://api.github.com/repos/desk703/workspace-kit/releases/latest";
const DOWNLOAD: &str = "https://github.com/desk703/workspace-kit/releases/download";
type Result<T> = std::result::Result<T, Failure>;

#[derive(Debug)]
enum Failure {
    Development,
    Invalid,
    Major(String),
    Transport,
    Http(u16),
    Checksum(String),
    Package,
    Platform,
    Verification(String),
    Changed,
    Io(io::Error),
    #[cfg(windows)]
    Restore(PathBuf, io::Error),
}
impl From<io::Error> for Failure {
    fn from(e: io::Error) -> Self {
        Self::Io(e)
    }
}
impl Failure {
    fn message(self, l: Language) -> String {
        match self {
            Self::Development => l
                .text("install an official release first", "请先安装正式发行版")
                .into(),
            Self::Invalid => l.text("invalid stable release", "稳定版信息无效").into(),
            Self::Major(v) if l.chinese() => {
                format!("请先查看 v{v} 的变更，再决定是否运行 wk update --major")
            }
            Self::Major(v) => format!("review v{v} before running wk update --major"),
            Self::Transport => l
                .text(
                    "GitHub release request failed or timed out",
                    "GitHub 发行请求失败或超时",
                )
                .into(),
            Self::Http(n) => format!("GitHub HTTP {n}"),
            Self::Checksum(name) if l.chinese() => format!("{name} 校验失败"),
            Self::Checksum(name) => format!("checksum mismatch for {name}"),
            Self::Package => l
                .text(
                    "expected a single wk executable",
                    "压缩包应只含一个 wk 可执行文件",
                )
                .into(),
            Self::Platform => l.text("unsupported platform", "不支持此平台").into(),
            Self::Verification(v) => format!("{} wk {v}", l.text("cannot verify", "无法验证")),
            Self::Changed => l
                .text("wk changed during update", "升级期间 wk 已改变")
                .into(),
            Self::Io(e) if e.kind() == io::ErrorKind::FileTooLarge => {
                l.text("release file too large", "发行文件过大").into()
            }
            Self::Io(e) => format!("{} ({e})", l.text("update failed", "升级失败")),
            #[cfg(windows)]
            Self::Restore(p, e) => format!(
                "{} {} ({e})",
                l.text("restore wk from", "请从以下路径恢复 wk"),
                p.display()
            ),
        }
    }
}

#[derive(Debug, Serialize, Default)]
struct Report {
    current: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    latest: Option<String>,
    available: bool,
    major: bool,
    updated: bool,
}

impl Report {
    fn render(&self, l: Language, json: bool) -> String {
        if json {
            return format!(
                "{}\n",
                serde_json::json!({"schemaVersion":2,"version":self.current,"result":self})
            );
        }
        let current = &self.current;
        let message = match &self.latest {
            None if current == "dev" => l
                .text(
                    "Development build. Install an official release first.",
                    "开发构建，请先安装正式发行版。",
                )
                .into(),
            None => l.text("No stable release found.", "暂无稳定版本。").into(),
            Some(latest) if self.updated => {
                format!("{} {latest}", l.text("Updated wk to", "wk 已升级至"))
            }
            Some(_) if !self.available => format!(
                "{} {current}",
                l.text("No newer release.", "没有更新版本。")
            ),
            Some(latest) => {
                let hint = if self.major {
                    l.text(
                        "Review changes before using wk update --major.",
                        "跨主版本，请先查看变更再决定是否运行 wk update --major。",
                    )
                } else {
                    l.text("To install, run wk update.", "如需升级，运行 wk update。")
                };
                format!("{current} → {latest} {hint}")
            }
        };
        format!("{message}\n")
    }
}

#[derive(Deserialize)]
struct Release {
    tag_name: String,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    prerelease: bool,
}

fn platform() -> Result<(&'static str, &'static str)> {
    let os = match std::env::consts::OS {
        "macos" => "darwin",
        other => other,
    };
    let arch = match std::env::consts::ARCH {
        "x86_64" => "amd64",
        "aarch64" => "arm64",
        _ => return Err(Failure::Platform),
    };
    if !wk_release::PLATFORMS
        .iter()
        .any(|&(o, a, _)| o == os && a == arch)
    {
        return Err(Failure::Platform);
    }
    Ok((os, arch))
}

fn request(url: &str, limit: u64, timeout: Duration) -> Result<Option<Vec<u8>>> {
    if timeout.is_zero() {
        return Err(Failure::Transport);
    }
    let builder = ureq::Agent::config_builder();
    #[cfg(windows)]
    let builder = builder.tls_config(
        ureq::tls::TlsConfig::builder()
            .provider(ureq::tls::TlsProvider::NativeTls)
            .root_certs(ureq::tls::RootCerts::PlatformVerifier)
            .build(),
    );
    let agent: ureq::Agent = builder
        .https_only(true)
        .proxy(None)
        .user_agent("workspace-kit")
        .http_status_as_error(false)
        .timeout_global(Some(timeout))
        .build()
        .into();
    let mut response = agent.get(url).call().map_err(|_| Failure::Transport)?;
    match response.status().as_u16() {
        200 => Ok(Some(limited(response.body_mut().as_reader(), limit)?)),
        404 if url == LATEST => Ok(None),
        n => Err(Failure::Http(n)),
    }
}

fn run(
    current: &str,
    check: bool,
    major: bool,
    mut fetch: impl FnMut(&str, u64, Duration) -> Result<Option<Vec<u8>>>,
    executable: impl FnOnce() -> io::Result<PathBuf>,
) -> Result<Report> {
    let mut report = Report {
        current: current.into(),
        ..Report::default()
    };
    if !stable(current) {
        return if check && current == "dev" {
            Ok(report)
        } else {
            Err(Failure::Development)
        };
    }
    let Some(data) = fetch(LATEST, 1 << 20, Duration::from_secs(5))? else {
        return Ok(report);
    };
    let release: Release = serde_json::from_slice(&data).map_err(|_| Failure::Invalid)?;
    let tag = release.tag_name;
    let next = tag
        .strip_prefix('v')
        .filter(|_| !release.prerelease && !release.draft)
        .ok_or(Failure::Invalid)?;
    let order = compare(next, current).ok_or(Failure::Invalid)?;
    report.latest = Some(next.into());
    if order != Ordering::Greater {
        return Ok(report);
    }
    report.available = true;
    report.major = next.split('.').next() != current.split('.').next();
    if check {
        return Ok(report);
    }
    if report.major && !major {
        return Err(Failure::Major(next.into()));
    }
    let (os, arch) = platform()?;
    let original = install::Original::open(executable()?)?;
    let start = Instant::now();
    let mut get = |asset: &str, limit| {
        fetch(
            &format!("{DOWNLOAD}/{tag}/{asset}"),
            limit,
            Duration::from_secs(60).saturating_sub(start.elapsed()),
        )?
        .ok_or(Failure::Http(404))
    };
    let manifest = get("SHA256SUMS", 4096)?;
    let name = package_name(&tag, os, arch);
    let package = get(&name, PACKAGE_LIMIT)?;
    let expected = checksum(&package, &name);
    if !manifest
        .split(|&b| b == b'\n')
        .any(|line| line == expected.as_bytes())
    {
        return Err(Failure::Checksum(name));
    }
    let binary = unpack(&package, os == "windows").map_err(|_| Failure::Package)?;
    original.replace(&binary, current, next)?;
    report.updated = true;
    Ok(report)
}

pub(super) fn execute(options: &Options) -> std::result::Result<(String, bool), String> {
    run(
        VERSION,
        options.check_only,
        options.major,
        request,
        std::env::current_exe,
    )
    .map(|report| (report.render(options.lang, options.json), report.updated))
    .map_err(|e| e.message(options.lang))
}
