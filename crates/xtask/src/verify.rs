//! Run the source suite once. A comparison binary receives only public CLI
//! tests. Capture observed outcomes even when the candidate failed.
use super::{
    Command, Path, PathBuf, Result, USAGE, atomic, build, capture, cargo, check, compiler, host,
};
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::{collections::BTreeMap, fs};

type Map = BTreeMap<String, String>;
const REPORT: &str = "tests/.runs/latest.json";

#[derive(Default)]
pub(crate) struct Options {
    pub(crate) regression: bool,
    pub(crate) candidate: Option<PathBuf>,
    pub(crate) compare: Option<PathBuf>,
    pub(crate) race: bool,
}

impl Options {
    pub(crate) fn parse(args: &[String]) -> Result<Self> {
        let mut options = Self::default();
        let mut items = args.iter();
        while let Some(arg) = items.next() {
            let (key, value) = arg
                .split_once('=')
                .map_or((arg.as_str(), None), |(k, v)| (k, Some(v)));
            let mut path = || {
                value
                    .or_else(|| items.next().map(String::as_str))
                    .filter(|s| !s.is_empty() && (value.is_some() || !s.starts_with('-')))
                    .map(PathBuf::from)
                    .ok_or(USAGE)
            };
            match key {
                "-regression" | "--regression" if value.is_none() => options.regression = true,
                "-race" | "--race" if value.is_none() => options.race = true,
                "-candidate" | "--candidate" if options.candidate.is_none() => {
                    options.candidate = Some(path()?)
                }
                "-compare" | "--compare" if options.compare.is_none() => {
                    options.compare = Some(path()?)
                }
                _ => return Err(USAGE.into()),
            }
        }
        if options.regression && options.candidate.is_some() {
            return Err(USAGE.into());
        }
        Ok(options)
    }
}

#[derive(Default, Serialize)]
#[serde(rename_all = "camelCase")]
struct Report {
    rust_version: String,
    platform: String,
    race: bool,
    suite: String,
    passed: bool,
    stage: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    error: Option<String>,
    candidate: Run,
    #[serde(skip_serializing_if = "Option::is_none")]
    baseline: Option<Run>,
    changes: Map,
}
#[derive(Default, Serialize)]
struct Run {
    version: String,
    sha256: String,
    cases: Map,
    observations: Map,
    failures: Map,
}

fn digest(path: &Path) -> Result<String> {
    if !path.symlink_metadata()?.is_file() {
        return Err("expected regular file".into());
    }
    let mut hash = Sha256::new();
    std::io::copy(&mut fs::File::open(path)?, &mut hash)?;
    Ok(format!("{:x}", hash.finalize()))
}

fn suite() -> Result<String> {
    fn visit(dir: &Path, rows: &mut Map) -> Result<()> {
        if !dir.symlink_metadata()?.is_dir() {
            return Err(format!("invalid input {}", dir.display()).into());
        }
        for item in fs::read_dir(dir)? {
            let p = item?.path();
            if p.symlink_metadata()?.is_dir() {
                visit(&p, rows)?
            } else {
                let key = p
                    .to_str()
                    .ok_or("invalid path")?
                    .replace(std::path::MAIN_SEPARATOR, "/");
                rows.insert(key, digest(&p)?);
            }
        }
        Ok(())
    }
    let mut inputs = Map::new();
    for root in ["crates", "examples", "scripts", ".cargo"] {
        visit(Path::new(root), &mut inputs)?;
    }
    for file in [
        "Cargo.toml",
        "Cargo.lock",
        "workspace-kit.json",
        "tests/agent-cases.md",
    ] {
        inputs.insert(file.into(), digest(Path::new(file))?);
    }
    let mut hash = Sha256::new();
    for (key, value) in inputs {
        hash.update(format!("{key}\0{value}\n"));
    }
    Ok(format!("{:x}", hash.finalize()))
}

impl Run {
    // Cargo owns the verdict. Read only libtest's result rows for the report,
    // never lines that a test printed in its captured stdout.
    fn record(&mut self, text: &str, success: bool) -> Result<()> {
        // Each binary prints its result rows together, before captured output.
        for (index, suite) in text.split("\ntest result: ").enumerate() {
            let mut lines = suite.lines();
            let Some(header) = lines.find(|s| s.starts_with("running ")) else {
                continue;
            };
            let count = header
                .split_whitespace()
                .nth(1)
                .ok_or("missing test count")?
                .parse::<usize>()?;
            let mut names = BTreeMap::new();
            for _ in 0..count {
                let (id, state) = lines
                    .next()
                    .and_then(|s| s.strip_prefix("test "))
                    .and_then(|s| s.rsplit_once(" ... "))
                    .ok_or("incomplete cargo test output")?;
                // Two binaries can legitimately use the same test name.
                let key = if self.cases.contains_key(id) {
                    format!("{id} [suite {}]", index + 1)
                } else {
                    id.to_owned()
                };
                if names.insert(id, key.clone()).is_some() {
                    return Err(format!("duplicate test {id}").into());
                }
                let status = match state {
                    "ok" => "pass",
                    "FAILED" => {
                        self.failures.insert(key.clone(), String::new());
                        "fail"
                    }
                    s if s.starts_with("ignored") => "skip",
                    _ => return Err(format!("unknown test outcome {state}").into()),
                };
                self.cases.insert(key, status.into());
            }
            let mut log = None;
            for line in lines {
                if let Some(id) = line
                    .strip_prefix("---- ")
                    .and_then(|s| s.strip_suffix(" stdout ----"))
                {
                    log = names.get(id);
                    continue;
                }
                let Some(id) = log else { continue };
                if let Some(value) = line.strip_prefix("OBSERVE: ") {
                    self.observations.insert(id.clone(), value.trim().into());
                    println!("observation {id} {value}");
                }
                if let Some(body) = self.failures.get_mut(id)
                    && body.len() < 8192
                {
                    body.extend(line.chars().take(2048));
                    body.push('\n');
                }
            }
        }
        if self.cases.is_empty() || self.failures.is_empty() != success {
            return Err("incomplete cargo test output".into());
        }
        Ok(())
    }

    fn test(
        &mut self,
        binary: Option<&Path>,
        compare: bool,
        race: bool,
        platform: &str,
    ) -> Result<()> {
        let mut cmd = cargo();
        cmd.args(["test", "--locked", "--no-fail-fast"]);
        if compare {
            cmd.args(["-p", "wk-cli", "--test", "queries"]);
        } else {
            cmd.arg("--workspace");
        }
        if race {
            cmd.args(["--target", platform, "-Zbuild-std"])
                .env("RUSTFLAGS", "-Zsanitizer=thread")
                .env("RUSTDOCFLAGS", "-Zsanitizer=thread");
        }
        if let Some(exe) = binary {
            self.sha256 = digest(exe)?;
            let version = capture(Command::new(exe).arg("version"))?;
            self.version = String::from_utf8(version.stdout)?.trim().into();
            if self.version != "dev" && !wk_release::stable(&self.version) {
                return Err("invalid wk version".into());
            }
            println!("wk {}  sha256={}", self.version, &self.sha256[..12]);
            cmd.env("WK_TEST_BINARY", exe)
                .env("WK_TEST_VERSION", &self.version);
        }
        let out = cmd
            .args([
                "--",
                "--format",
                "pretty",
                "--color",
                "never",
                "--show-output",
            ])
            .env_remove("RUST_TEST_NOCAPTURE")
            .output()?;
        if !out.status.success() {
            eprintln!("{}", String::from_utf8_lossy(&out.stderr));
        }
        self.record(&String::from_utf8(out.stdout)?, out.status.success())?;
        if let Some(exe) = binary
            && digest(exe)? != self.sha256
        {
            return Err("tested program changed during verification".into());
        }
        for (id, body) in &self.failures {
            eprintln!("{id}\n{body}");
        }
        Ok(())
    }
}

impl Report {
    fn verify(&mut self, options: Options) -> Result<()> {
        self.stage = "inputs";
        self.suite = suite()?;
        let rustc = compiler()?;
        self.rust_version = rustc
            .lines()
            .next()
            .ok_or("missing compiler version")?
            .into();
        self.platform = host(&rustc)?.into();
        self.race = options.race;
        // A candidate can itself live in target/debug. Preserve both inputs
        // before any Cargo command can rebuild them.
        let tmp = tempfile::tempdir()?;
        let keep = |path: PathBuf, name: &str| -> Result<PathBuf> {
            let output = tmp
                .path()
                .join(format!("{name}{}", std::env::consts::EXE_SUFFIX));
            fs::copy(path.canonicalize()?, &output)?;
            Ok(output.canonicalize()?)
        };
        let mut exe = options.candidate.map(|p| keep(p, "wk")).transpose()?;
        let other = options.compare.map(|p| keep(p, "reference")).transpose()?;
        self.stage = "format";
        check(cargo().args(["fmt", "--all", "--", "--check"]))?;
        self.stage = "clippy";
        check(cargo().args([
            "clippy",
            "--workspace",
            "--all-targets",
            "--locked",
            "--",
            "-D",
            "warnings",
        ]))?;
        if exe.is_none() && (options.regression || other.is_some()) {
            self.stage = "build";
            exe = Some(keep(build("dev", None)?, "wk")?);
        }
        self.stage = "tests";
        self.candidate
            .test(exe.as_deref(), false, options.race, &self.platform)?;
        if let Some(other) = other {
            self.stage = "comparison";
            let reference = self.baseline.insert(Run::default());
            reference.test(Some(&other), true, false, &self.platform)?;
            for (id, before) in &reference.cases {
                let after = self
                    .candidate
                    .cases
                    .get(id)
                    .ok_or("missing candidate comparison")?;
                let old = reference.observations.get(id);
                let new = self.candidate.observations.get(id);
                if before != after || old != new {
                    let change = format!(
                        "{before} {} -> {after} {}",
                        old.map_or("", String::as_str),
                        new.map_or("", String::as_str)
                    );
                    println!("difference {id} {change}");
                    self.changes.insert(id.clone(), change);
                }
            }
        }
        self.stage = "tests";
        if !self.candidate.failures.is_empty() {
            return Err("candidate tests failed".into());
        }
        for (id, status) in &self.candidate.cases {
            if status == "skip" {
                eprintln!("skipped {id}");
            }
        }
        if self.candidate.cases.values().any(|v| v != "pass") {
            return Err("candidate suite incomplete".into());
        }
        if self.suite != suite()? {
            return Err("test inputs changed during verification".into());
        }
        self.stage = "complete";
        Ok(())
    }
}

pub(crate) fn run(options: Options) -> Result<()> {
    let path = Path::new(REPORT);
    if !Path::new("tests").symlink_metadata()?.is_dir() {
        return Err("invalid tests directory".into());
    }
    fs::create_dir_all("tests/.runs")?;
    let mut report = Report::default();
    let result = report.verify(options);
    report.passed = result.is_ok();
    report.error = result.as_ref().err().map(ToString::to_string);
    let mut bytes = serde_json::to_vec_pretty(&report)?;
    bytes.push(b'\n');
    atomic(path, &bytes)?;
    println!(
        "{} checks, {} failed. {REPORT}",
        report.candidate.cases.len(),
        report.candidate.failures.len()
    );
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn candidate_baseline_and_flag_conflicts() {
        let parse =
            |args: &[&str]| Options::parse(&args.iter().map(|a| a.to_string()).collect::<Vec<_>>());
        for args in [
            &["--regression", "--candidate=other"][..],
            &["--compare"],
            &["--candidate", "--race"],
            &["--candidate=a", "--candidate=b"],
            &["extra"],
        ] {
            assert!(parse(args).is_err());
        }
        let opts = parse(&["-candidate", "a", "--compare=b", "--race"]).unwrap();
        assert!(
            opts.race && opts.candidate == Some("a".into()) && opts.compare == Some("b".into())
        );
    }
    #[test]
    fn same_name_in_two_binaries_and_captured_output_are_independent() {
        let mut report = Run::default();
        let output = "running 1 test
test example ... ok
---- example stdout ----
running 1 test
test phantom ... FAILED
OBSERVE: first
test result: ok. 1 passed

running 1 test
test example ... ok
---- example stdout ----
OBSERVE: second
test result: ok. 1 passed";
        report.record(output, true).unwrap();
        assert_eq!(report.cases.len(), 2);
        assert_eq!(report.observations["example"], "first");
        assert_eq!(report.observations["example [suite 2]"], "second");
    }

    #[test]
    fn truncated_duplicate_failed_skipped_and_observed_results_remain_distinct() {
        for (text, code) in [
            ("", true),
            ("running 1 test\ntest example ... ok\n", false),
            (
                "running 2 tests\ntest example ... ok\ntest example ... ok",
                true,
            ),
            ("running 1 test\ntest example ... FAILED", true),
            ("running 2 tests\ntest example ... ok", true),
        ] {
            assert!(Run::default().record(text, code).is_err());
        }
        let mut report = Run::default();
        report.record("running 3 tests\ntest bad ... FAILED\ntest pending ... ignored\ntest good ... ok\n---- bad stdout ----\nreason\n---- good stdout ----\nOBSERVE: read card",false).unwrap();
        assert!(report.failures["bad"].contains("reason"));
        assert_eq!(report.cases["pending"], "skip");
        assert_eq!(report.observations["good"], "read card");
    }
}
