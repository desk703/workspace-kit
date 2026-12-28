//! Auto is resolved only when a localized response or generated file is needed.
//! The CLI executes one command per process. Explicit language flags never
//! need to query system preferences, even when WK_LANG was set to auto.
use std::{env, sync::OnceLock};

#[derive(Default, Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Language {
    #[default]
    English,
    Chinese,
    Auto,
}

impl Language {
    pub(super) fn parse(value: &str) -> Option<Self> {
        match value.trim().replace('_', "-").to_ascii_lowercase().as_str() {
            "en" | "en-us" | "en-gb" => Some(Self::English),
            "zh" | "zh-cn" | "zh-hans" => Some(Self::Chinese),
            "auto" => Some(Self::Auto),
            _ => None,
        }
    }

    pub(super) fn chinese(self) -> bool {
        static AUTO: OnceLock<bool> = OnceLock::new();
        match self {
            Self::English => false,
            Self::Chinese => true,
            Self::Auto => {
                *AUTO.get_or_init(|| system_chinese(|key| env::var(key).ok(), native_chinese))
            }
        }
    }

    pub(super) fn text(self, en: &'static str, zh: &'static str) -> &'static str {
        if self.chinese() { zh } else { en }
    }
}

fn chinese_tag(value: &str) -> bool {
    value
        .trim()
        .split(['-', '_', '.', '@'])
        .next()
        .is_some_and(|tag| tag.eq_ignore_ascii_case("zh"))
}

fn system_chinese(get: impl Fn(&str) -> Option<String>, native: impl FnOnce() -> bool) -> bool {
    for key in ["LC_ALL", "LC_MESSAGES", "LANG"] {
        if let Some(tag) = get(key)
            && !tag.trim().is_empty()
        {
            return chinese_tag(&tag);
        }
    }
    native()
}

#[cfg(windows)]
#[allow(unsafe_code)]
fn native_chinese() -> bool {
    // SAFETY: The system call takes no arguments and returns a LANGID by value.
    let id = unsafe { windows_sys::Win32::Globalization::GetUserDefaultUILanguage() };
    id & 0x03ff == 0x04
}

#[cfg(not(any(target_os = "macos", windows)))]
fn native_chinese() -> bool {
    false
}

#[cfg(target_os = "macos")]
fn native_chinese() -> bool {
    let mut command = std::process::Command::new("/usr/bin/defaults");
    command
        .env_clear()
        .current_dir("/")
        .args(["read", "-g", "AppleLanguages"]);
    mac::first_preference(command, std::time::Duration::from_secs(1))
}

#[cfg(target_os = "macos")]
mod mac {
    use super::chinese_tag;
    use std::{
        io::Read,
        process::{Command, Stdio},
        time::{Duration, Instant},
    };

    pub(super) fn first_preference(mut command: Command, limit: Duration) -> bool {
        let until = Instant::now() + limit;
        let Ok(mut child) = command
            .stdin(Stdio::null())
            .stderr(Stdio::null())
            .stdout(Stdio::piped())
            .spawn()
        else {
            return false;
        };
        // Do not start a blocking read while the utility is running. A
        // full pipe, stalled process or failed wait takes the timeout path.
        loop {
            match child.try_wait() {
                Ok(Some(status)) => {
                    return status.success() && child.stdout.take().is_some_and(parse);
                }
                Ok(None) if Instant::now() < until => std::thread::sleep(Duration::from_millis(5)),
                _ => {
                    let _ = child.kill();
                    let _ = child.wait();
                    return false;
                }
            }
        }
    }

    fn parse(input: impl Read) -> bool {
        let mut first = Vec::new();
        for byte in std::io::BufReader::with_capacity(257, input.take(257)).bytes() {
            match byte {
                Ok(b',' | b')') => {
                    return std::str::from_utf8(&first).is_ok_and(|s| {
                        chinese_tag(s.trim_matches([' ', '\r', '\n', '\t', '"', '(']))
                    });
                }
                Ok(b) => first.push(b),
                Err(_) => return false,
            }
        }
        false
    }

    #[test]
    fn native_output_is_bounded_and_only_the_first_language_counts() {
        assert!(parse(b"(\n   \"zh-Hans-CN\",\n en\n)".as_slice()));
        assert!(parse(b"( ZH_Hant )".as_slice()));
        for text in [
            b"(en,zh)".as_slice(),
            b"",
            b"()",
            b"zh",
            b"(\xffzh)",
            b"(fr)",
        ] {
            assert!(!parse(text));
        }
        assert!(!parse(format!("({}zh)", " ".repeat(270)).as_bytes()));
    }

    #[test]
    fn native_failures_are_bounded_and_reaped() {
        const CHILD: &str = "WK_LANGUAGE_TEST_CHILD";
        if std::env::var_os(CHILD).is_some() {
            std::thread::sleep(Duration::from_secs(6));
            return;
        }
        let mut command = Command::new(std::env::current_exe().unwrap());
        command.env_clear().env(CHILD, "1").args([
            "--exact",
            "language::mac::native_failures_are_bounded_and_reaped",
        ]);
        let start = Instant::now();
        assert!(!first_preference(command, Duration::from_millis(80)));
        assert!(start.elapsed() < Duration::from_secs(3));
        assert!(!first_preference(
            Command::new("/dev/null"),
            Duration::from_secs(1)
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn locale_precedence_includes_posix_and_falls_back_only_when_empty() {
        for (all, messages, lang, expected) in [
            ("C.UTF-8", "zh", "zh_CN.UTF-8", false),
            ("", "POSIX", "zh_CN", false),
            ("", " zh_CN.UTF-8 ", "en_US.UTF-8", true),
            ("zh-Hant-TW", "en", "en", true),
            ("", "", "ZH@variant", true),
            ("", "", "fr_FR", false),
        ] {
            let get = |key: &str| {
                Some(
                    match key {
                        "LC_ALL" => all,
                        "LC_MESSAGES" => messages,
                        "LANG" => lang,
                        _ => panic!(),
                    }
                    .into(),
                )
            };
            assert_eq!(
                system_chinese(get, || panic!("unneeded native lookup")),
                expected
            );
        }
        for expected in [false, true] {
            assert_eq!(system_chinese(|_| Some(" ".into()), || expected), expected);
        }
    }
}
