//! One disposable bare Git snapshot per explicit store operation. No checkout,
//! worktree hooks, filters, staging of workspace files, force-push or merging.
use kit_core::{
    Error, Workspace,
    todo::{LIMIT, Todo, TodoError as Failure, TodoStore},
};
use std::{
    env,
    io::Write,
    path::Path,
    process::{Command, Stdio},
};
use tempfile::TempDir;

type Result<T> = std::result::Result<T, Error>;
const BRANCH: &str = "refs/heads/wk-todos";

pub(super) fn endpoint() -> Result<String> {
    let url = env::var("WK_TODO_STORE").map_err(|_| Failure::Store)?;
    let https = url.strip_prefix("https://").is_some_and(|s| {
        s.split_once('/')
            .is_some_and(|(host, path)| !host.is_empty() && !path.is_empty())
            && !s.contains(['@', '#', '?', '\\'])
            && !s.contains(char::is_whitespace)
    });
    if url.chars().any(char::is_control) || !(https || Path::new(&url).is_absolute()) {
        return Err(Failure::Store.into());
    }
    Ok(url)
}

pub(super) struct GitStore {
    temp: TempDir,
    endpoint: String,
    identity: String,
    parent: Option<String>,
}

impl GitStore {
    fn git(&self, args: &[&str], input: Option<&str>) -> Result<String> {
        let mut cmd = Command::new("git");
        for (key, _) in env::vars_os() {
            if key
                .to_string_lossy()
                .to_ascii_uppercase()
                .starts_with("GIT_")
            {
                cmd.env_remove(key);
            }
        }
        // Only accept a user-selected local repository or HTTPS endpoint.
        let protocol = if self.endpoint.starts_with("https://") {
            "https"
        } else {
            "file"
        };
        cmd.current_dir(self.temp.path())
            .env("GIT_ALLOW_PROTOCOL", protocol)
            .env("GIT_TERMINAL_PROMPT", "0")
            .env("GIT_NO_LAZY_FETCH", "1")
            .args([
                "-c",
                "user.name=Workspace Kit",
                "-c",
                "user.email=wk@localhost",
                "-c",
                "core.hooksPath=disabled-hooks",
                "-c",
                "commit.gpgsign=false",
                "-c",
                "push.followTags=false",
            ])
            .args(args)
            .stdin(if input.is_some() {
                Stdio::piped()
            } else {
                Stdio::null()
            })
            .stderr(Stdio::null())
            .stdout(Stdio::piped());
        let mut child = cmd.spawn()?;
        let sent = if let Some(data) = input {
            child.stdin.take().unwrap().write_all(data.as_bytes())
        } else {
            Ok(())
        };
        let result = child.wait_with_output()?;
        if !result.status.success() || sent.is_err() {
            return Err(Failure::Transport.into());
        }
        String::from_utf8(result.stdout).map_err(|_| Failure::Invalid.into())
    }
    pub fn open(url: String) -> Result<Self> {
        let mut store = Self {
            temp: tempfile::tempdir()?,
            identity: Workspace::todo_store_id(&url),
            endpoint: url,
            parent: None,
        };
        store.git(&["init", "--bare", "--quiet", "--template="], None)?;
        let refs = store.git(&["ls-remote", "--refs", &store.endpoint, BRANCH], None)?;
        if !refs.is_empty() {
            store.git(
                &[
                    "fetch",
                    "--no-recurse-submodules",
                    "--no-tags",
                    "--depth=1",
                    &store.endpoint,
                    BRANCH,
                ],
                None,
            )?;
            let head = store.git(&["rev-parse", "FETCH_HEAD"], None)?;
            store.parent = Some(head.trim().into());
        }
        Ok(store)
    }
    fn tree(&self, path: &str) -> Result<String> {
        let Some(parent) = &self.parent else {
            return Ok(String::new());
        };
        self.git(&["ls-tree", "-z", parent, "--", path], None)
    }
    fn read(&self, path: &str) -> Result<Option<String>> {
        let entry = self.tree(path)?;
        if entry.is_empty() {
            return Ok(None);
        }
        let (header, name) = entry
            .trim_end_matches('\0')
            .split_once('\t')
            .ok_or(Failure::Invalid)?;
        let oid = header
            .strip_prefix("100644 blob ")
            .ok_or(Failure::Invalid)?;
        if name != path {
            return Err(Failure::Invalid.into());
        }
        let size = self.git(&["cat-file", "-s", oid], None)?;
        if size.trim().parse::<usize>().map_err(|_| Failure::Invalid)? > LIMIT {
            return Err(Failure::Invalid.into());
        }
        self.git(&["cat-file", "blob", oid], None).map(Some)
    }
}

impl TodoStore for GitStore {
    fn identity(&self) -> &str {
        &self.identity
    }
    fn routes(&self) -> Result<Option<String>> {
        self.read("routes.json")
    }
    fn ids(&self, workspace: &str) -> Result<Vec<String>> {
        let prefix = format!("{workspace}/todo/");
        self.tree(&prefix)?
            .split_terminator('\0')
            .map(|row| {
                let (_, path) = row.split_once('\t').ok_or(Failure::Invalid)?;
                let id = path
                    .strip_prefix(&prefix)
                    .and_then(|s| s.strip_suffix(".md"))
                    .ok_or(Failure::Invalid)?;
                Ok(id.to_owned())
            })
            .collect()
    }
    fn get(&self, workspace: &str, id: &str) -> Result<Option<Todo>> {
        self.read(&format!("{workspace}/todo/{id}.md"))?
            .map(|text| Todo::parse(&text, workspace, id))
            .transpose()
    }
    fn put(&mut self, todo: &Todo) -> Result<()> {
        let data = todo.markdown()?;
        let path = todo.path();
        if let Some(head) = &self.parent {
            // update-index must never convert an existing non-directory ancestor.
            for prefix in [
                &todo.meta.workspace_id,
                &format!("{}/todo", todo.meta.workspace_id),
            ] {
                let entry = self.tree(prefix)?;
                if !entry.is_empty() && !entry.starts_with("040000 tree ") {
                    return Err(Failure::Invalid.into());
                }
            }
            self.git(&["read-tree", head], None)?;
        }
        let blob = self.git(&["hash-object", "-w", "--stdin"], Some(&data))?;
        self.git(
            &[
                "update-index",
                "--add",
                "--cacheinfo",
                "100644",
                blob.trim(),
                &path,
            ],
            None,
        )?;
        let tree = self.git(&["write-tree"], None)?;
        let mut args = vec!["commit-tree", tree.trim(), "-m", "Update shared Todo"];
        if let Some(head) = &self.parent {
            args.extend(["-p", head])
        }
        let commit = self.git(&args, None)?;
        // Sibling commits from racing clients cannot both fast-forward this ref.
        let spec = format!("{}:{BRANCH}", commit.trim());
        self.git(&["push", &self.endpoint, &spec], None)
            .map_err(|_| Failure::Push)?;
        self.parent = Some(commit.trim().into());
        Ok(())
    }
}
