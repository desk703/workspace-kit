//! A short-lived Git checkout with an index only. Materialize just the one
//! Markdown file to add. No workspace files or remote trees are checked out.
use kit_core::{
    Error, Language, Workspace,
    todo::{LIMIT, Todo, TodoError as Failure, TodoStore},
};
use std::{
    env, fs,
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
    initialized: bool,
    lang: Language,
}

impl GitStore {
    fn git(&self, args: &[&str]) -> Result<String> {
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
            .stdin(Stdio::null())
            .stderr(Stdio::null())
            .stdout(Stdio::piped());
        let result = cmd.output()?;
        if !result.status.success() {
            return Err(Failure::Transport.into());
        }
        String::from_utf8(result.stdout).map_err(|_| Failure::Invalid.into())
    }
    pub fn open(url: String, lang: Language) -> Result<Self> {
        let mut store = Self {
            temp: tempfile::tempdir()?,
            identity: Workspace::todo_store_id(&url),
            endpoint: url,
            initialized: false,
            lang,
        };
        let refs = store.git(&["ls-remote", "--refs", &store.endpoint, BRANCH])?;
        if refs.is_empty() {
            store.git(&["init", "--quiet", "--template=", "-b", "wk-todos"])?;
        } else {
            store.git(&[
                "clone",
                "--quiet",
                "--template=",
                "--no-local",
                "--no-checkout",
                "--no-tags",
                "--single-branch",
                "--depth=1",
                "-b",
                "wk-todos",
                &store.endpoint,
                ".",
            ])?;
            // Loading the index also works after the last Todo was removed.
            store.git(&["read-tree", "HEAD"])?;
            store.initialized = true;
        }
        // Ignore attributes from the store when staging the generated file.
        let info = store.temp.path().join(".git/info");
        fs::create_dir_all(&info)?;
        fs::write(
            info.join("attributes"),
            "* -filter -ident -text -working-tree-encoding\n",
        )?;
        Ok(store)
    }

    // A missing branch does not establish that each cached record was removed.
    pub fn has_branch(&self) -> bool {
        self.initialized
    }

    fn read(&self, path: Option<&str>) -> Result<Vec<Todo>> {
        if !self.initialized {
            return Ok(Vec::new());
        }
        let mut args = vec!["ls-tree", "-rlz", "HEAD", "--"];
        if let Some(path) = path {
            args.push(path);
        }
        let entries = self.git(&args)?;
        let mut result = Vec::new();
        for entry in entries.split_terminator('\0') {
            let (head, name) = entry.split_once('\t').ok_or(Failure::Invalid)?;
            let Some((target, file)) = name.split_once("/todo/") else {
                continue;
            };
            let Some(id) = file.strip_suffix(".md") else {
                continue;
            };
            let mut fields = head.split_whitespace();
            if fields.next() != Some("100644") || fields.next() != Some("blob") {
                return Err(Failure::Invalid.into());
            }
            let oid = fields.next().ok_or(Failure::Invalid)?;
            let size = fields
                .next()
                .and_then(|s| s.parse::<usize>().ok())
                .ok_or(Failure::Invalid)?;
            if size > LIMIT {
                return Err(Failure::Invalid.into());
            }
            let data = self.git(&["cat-file", "blob", oid])?;
            result.push(Todo::parse(&data, target, id)?);
        }
        Ok(result)
    }

    fn send(&mut self, message: &str) -> Result<()> {
        self.git(&["commit", "--quiet", "-m", message])?;
        self.git(&["push", &self.endpoint, "HEAD:refs/heads/wk-todos"])
            .map_err(|_| Failure::Push)?;
        self.initialized = true;
        Ok(())
    }
}

impl TodoStore for GitStore {
    fn identity(&self) -> &str {
        &self.identity
    }

    fn records(&self) -> Result<Vec<Todo>> {
        self.read(None)
    }
    fn get(&self, workspace: &str, id: &str) -> Result<Option<Todo>> {
        let path = format!("{workspace}/todo/{id}.md");
        let entries = self.read(Some(&path))?;
        if entries.iter().any(|t| t.path() != path) {
            return Err(Failure::Invalid.into());
        }
        Ok(entries.into_iter().next())
    }

    fn put(&mut self, todo: &Todo) -> Result<()> {
        let data = todo.markdown(self.lang)?;
        let path = todo.path();
        if self.initialized {
            // A path collision must never replace a tracked file or directory.
            for prefix in [
                &todo.meta.workspace_id,
                &format!("{}/todo", todo.meta.workspace_id),
            ] {
                let row = self.git(&["ls-tree", "HEAD", "--", prefix])?;
                if !row.is_empty() && !row.starts_with("040000 tree ") {
                    return Err(Failure::Invalid.into());
                }
            }
            let row = self.git(&["ls-tree", "HEAD", "--", &path])?;
            if !row.is_empty() && !row.starts_with("100644 blob ") {
                return Err(Failure::Invalid.into());
            }
        }
        let file = self.temp.path().join(&path);
        fs::create_dir_all(file.parent().unwrap())?;
        fs::write(file, data)?;
        self.git(&["add", "--", &path])?;
        if !self
            .git(&["diff", "--cached", "--name-only", "--", &path])?
            .is_empty()
        {
            self.send("Update shared Todo")?;
        }
        Ok(())
    }
    fn remove(&mut self, todo: &Todo) -> Result<()> {
        self.git(&["rm", "--cached", "--", &todo.path()])?;
        self.send("Remove shared Todo")
    }
}
