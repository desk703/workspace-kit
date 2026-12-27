//! Development and release entry points. Never executed by an ordinary workspace query.
#![forbid(unsafe_code)]
mod package;
mod verify;

use std::{
    env,
    error::Error,
    io::{self, Write},
    path::{Path, PathBuf},
    process::{Command, ExitCode, Output},
};

type Result<T> = std::result::Result<T, Box<dyn Error>>;
const USAGE: &str = "cargo xtask verify [--regression | --candidate FILE] [--compare FILE] [--race]\ncargo xtask package [dev | vX.Y.Z] [TARGET]\ncargo xtask finalize TAG DIR\ncargo xtask inspect TAG DIR";
fn cargo() -> Command {
    let mut cmd = Command::new(env!("CARGO"));
    cmd.env_remove("WK_TEST_BINARY")
        .env_remove("WK_TEST_VERSION")
        .env_remove("WK_VERSION");
    cmd
}
fn check(cmd: &mut Command) -> Result<()> {
    let code = cmd.status()?;
    if code.success() {
        Ok(())
    } else {
        Err(format!("{} failed ({code})", cmd.get_program().to_string_lossy()).into())
    }
}
fn capture(cmd: &mut Command) -> Result<Output> {
    let result = cmd.output()?;
    if !result.status.success() {
        io::stderr().write_all(&result.stderr)?;
        return Err(format!(
            "{} failed ({})",
            cmd.get_program().to_string_lossy(),
            result.status
        )
        .into());
    }
    Ok(result)
}
fn compiler() -> Result<String> {
    Ok(String::from_utf8(
        capture(Command::new("rustc").arg("-vV"))?.stdout,
    )?)
}
fn host(traits: &str) -> Result<&str> {
    traits
        .lines()
        .find_map(|line| line.strip_prefix("host: "))
        .ok_or_else(|| "missing host platform".into())
}

/// Read the path Cargo actually built, including a caller's custom target directory.
fn build(version: &str, target: Option<&str>) -> Result<PathBuf> {
    let mut cmd = cargo();
    cmd.args([
        "build",
        "--locked",
        "--release",
        "--bin",
        "wk",
        "--message-format=json-render-diagnostics",
    ])
    .env("WK_VERSION", version);
    // Keep local checkout and dependency cache paths out of packaged binaries.
    let mut flags = env::var("CARGO_ENCODED_RUSTFLAGS").unwrap_or_else(|_| {
        env::var("RUSTFLAGS")
            .unwrap_or_default()
            .split_whitespace()
            .collect::<Vec<_>>()
            .join("\x1f")
    });
    for (path, name) in [
        (env::current_dir()?, "workspace"),
        (
            PathBuf::from(env::var_os("CARGO_HOME").unwrap_or_default()),
            "cargo",
        ),
    ] {
        if path.is_absolute() {
            if !flags.is_empty() {
                flags.push('\x1f');
            }
            flags.push_str(&format!("--remap-path-prefix={}={name}", path.display()));
        }
    }
    cmd.env("CARGO_ENCODED_RUSTFLAGS", flags);
    if let Some(triple) = target {
        cmd.args(["--target", triple]);
    }
    let output = capture(&mut cmd)?;
    let mut paths = Vec::new();
    for line in String::from_utf8(output.stdout)?.lines() {
        let event: serde_json::Value = serde_json::from_str(line)?;
        if event["reason"] == "compiler-artifact"
            && event["target"]["name"] == "wk"
            && let Some(file) = event["executable"].as_str()
        {
            paths.push(PathBuf::from(file))
        }
    }
    match paths.as_slice() {
        [file] => Ok(file.canonicalize()?),
        _ => Err("missing unique wk executable".into()),
    }
}
fn atomic(path: &Path, data: &[u8]) -> Result<()> {
    let parent = path.parent().ok_or("missing output directory")?;
    if !parent.symlink_metadata()?.is_dir() {
        return Err("output directory must be a real directory".into());
    }
    if let Ok(meta) = path.symlink_metadata()
        && !meta.is_file()
    {
        return Err("output must be a regular file".into());
    }
    let mut tmp = tempfile::NamedTempFile::new_in(parent)?;
    tmp.write_all(data)?;
    tmp.as_file().sync_all()?;
    tmp.persist(path)?;
    Ok(())
}

fn execute(args: &[String]) -> Result<()> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()?;
    if root != env::current_dir()?.canonicalize()? {
        return Err("run from the Workspace Kit source root".into());
    }
    match args.split_first() {
        None => verify::run(Default::default()),
        Some((cmd, rest)) => match (cmd.as_str(), rest) {
            ("verify", args) => verify::run(verify::Options::parse(args)?),
            ("package", []) => package::run("dev", None),
            ("package", [tag]) => package::run(tag, None),
            ("package", [tag, triple]) => package::run(tag, Some(triple)),
            ("finalize", [tag, dir]) => package::manifest(tag, Path::new(dir), true),
            ("inspect", [tag, dir]) => package::manifest(tag, Path::new(dir), false),
            ("help" | "--help" | "-h", []) => {
                println!("{USAGE}");
                Ok(())
            }
            _ if cmd.starts_with('-') => verify::run(verify::Options::parse(args)?),
            _ => Err(USAGE.into()),
        },
    }
}
fn main() -> ExitCode {
    match execute(&env::args().skip(1).collect::<Vec<_>>()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            if e.to_string() == USAGE {
                ExitCode::from(2)
            } else {
                ExitCode::FAILURE
            }
        }
    }
}
