use crate::{ConfigIssue, Directory, Error, Result, WorkspaceId, valid_id};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
type Stamp = [u8; 32];

#[derive(Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct Link {
    pub id: String,
    pub path: String,
}

#[derive(Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct Check {
    pub description: String,
    pub command: Vec<String>,
}

#[derive(Default, Deserialize, Serialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct Shared {
    id: String,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    exclude: Vec<String>,
    schema_version: u8,
    name: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    description: String,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub repositories: BTreeMap<String, String>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub links: BTreeMap<String, Link>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    checks: BTreeMap<String, Check>,
}
#[derive(Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub(crate) struct Local {
    exclude: Vec<String>,
    pub links: BTreeMap<String, String>,
    pub repositories: BTreeMap<String, String>,
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Config {
    pub id: WorkspaceId,
    pub name: String,
    pub description: String,
    pub repositories: BTreeMap<String, String>,
    pub links: BTreeMap<String, Link>,
    pub local: Local,
    pub checks: BTreeMap<String, Check>,
    exclude: Vec<Pattern>,
    // Keep the exact configuration snapshot, including empty registrations.
    shared_stamp: Stamp,
    local_stamp: Option<Stamp>,
}

fn location(value: &str) -> bool {
    !value.trim().is_empty() && !value.contains(['\0', '\n', '\r'])
}

pub(crate) fn repository(value: &str) -> bool {
    let Some((owner, name)) = value.split_once('/') else {
        return false;
    };
    [owner, name].iter().all(|s| {
        !s.is_empty()
            && s.bytes().enumerate().all(|(i, b)| {
                b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_') || (i > 0 && b == b'.')
            })
    })
}

pub(crate) const SHARED: &str = "workspace-kit.json";
const LOCAL: &str = "workspace-kit.local.json";

fn settings<T: serde::de::DeserializeOwned>(dir: &Directory, file: &str) -> Result<(T, Stamp)> {
    let problem = |issue| Error::Config(issue).at(file);
    let (text, _) = dir.read(file, 64 << 10).map_err(|error| match error {
        Error::NotFile => problem(ConfigIssue::NotFile),
        Error::TooLarge => problem(ConfigIssue::TooLarge),
        Error::InvalidEncoding => problem(ConfigIssue::InvalidEncoding),
        e => e.at(file),
    })?;
    let mut decoder = serde_json::Deserializer::from_str(&text);
    let value = serde_json::Value::deserialize(&mut decoder).map_err(|e| {
        let message = if e.is_eof() {
            "unexpected EOF".to_string()
        } else {
            e.to_string()
        };
        problem(ConfigIssue::Syntax(message))
    })?;
    decoder
        .end()
        .map_err(|_| problem(ConfigIssue::TrailingData))?;
    // Serde accepts positional arrays for structs. Require objects at every
    // record boundary.
    let Some(object) = value.as_object() else {
        return Err(if file == SHARED {
            Error::InvalidConfig
        } else {
            problem(ConfigIssue::Syntax("expected a JSON object".into()))
        });
    };
    for (key, v) in object {
        let valid = match key.as_str() {
            "exclude" => v
                .as_array()
                .is_some_and(|a| a.iter().all(|x| x.is_string())),
            "repositories" | "links" if file == LOCAL || key == "repositories" => v
                .as_object()
                .is_some_and(|m| m.values().all(|x| x.is_string())),
            "links" | "checks" if file == SHARED => v
                .as_object()
                .is_some_and(|m| m.values().all(|x| x.is_object())),
            "schemaVersion" | "id" | "name" | "description" if file == SHARED => true,
            _ => return Err(problem(ConfigIssue::UnknownField(key.clone()))),
        };
        if !valid {
            return Err(problem(ConfigIssue::Syntax(format!("invalid {key} field"))));
        }
    }
    // Deserialize the source, not the map, so duplicate struct fields are rejected.
    let parsed =
        serde_json::from_str(&text).map_err(|e| problem(ConfigIssue::Syntax(e.to_string())))?;
    Ok((parsed, Sha256::digest(text.as_bytes()).into()))
}

fn patterns(list: &[String], file: &str) -> Result<Vec<Pattern>> {
    list.iter()
        .map(|pattern| {
            Pattern::parse(pattern).map_err(|_| Error::Config(ConfigIssue::Pattern).at(file))
        })
        .collect()
}

impl Shared {
    pub(crate) fn new(id: &str, name: &str) -> Self {
        Self {
            id: id.to_owned(),
            name: name.to_owned(),
            schema_version: 2,
            ..Self::default()
        }
    }
    pub(crate) fn read(dir: &Directory) -> Result<Self> {
        Ok(Self::load(dir)?.0)
    }
    pub(crate) fn encode(&self) -> Result<String> {
        self.validate()?;
        let json = serde_json::to_string_pretty(self).map_err(std::io::Error::other)?;
        // Match encoding/json's persisted escaping and include the trailing LF
        // in the same 64 KiB limit used by the reader.
        let mut data = json
            .replace('&', "\\u0026")
            .replace('<', "\\u003c")
            .replace('>', "\\u003e")
            .replace('\u{2028}', "\\u2028")
            .replace('\u{2029}', "\\u2029");
        data.push('\n');
        if data.len() > 64 << 10 {
            return Err(Error::Config(ConfigIssue::TooLarge).at(SHARED));
        }
        Ok(data)
    }

    fn validate_identity(&self) -> Result<()> {
        if self.schema_version != 2 || !valid_id(&self.id) || !location(&self.name) {
            return Err(Error::InvalidConfig.at(SHARED));
        }
        if (!self.description.is_empty() && self.description.trim().is_empty())
            || self.description.chars().any(char::is_control)
        {
            return Err(Error::Config(ConfigIssue::Syntax(
                "description must be a single line".into(),
            ))
            .at(SHARED));
        }
        Ok(())
    }

    fn load(dir: &Directory) -> Result<(Self, Vec<Pattern>, Stamp)> {
        let (s, stamp): (Shared, Stamp) = settings(dir, SHARED)?;
        let exclude = patterns(&s.exclude, SHARED)?;
        s.validate()?;
        Ok((s, exclude, stamp))
    }
    fn validate(&self) -> Result<()> {
        let s = self;
        s.validate_identity()?;
        for (key, id) in &s.repositories {
            if !valid_id(key) || !repository(id) {
                return Err(Error::Config(ConfigIssue::Repository {
                    key: key.clone(),
                    id: id.clone(),
                })
                .at(SHARED));
            }
        }
        for (key, link) in &s.links {
            if !valid_id(key)
                || !valid_id(&link.id)
                || link.id == s.id
                || !location(&link.path)
                || link.path.starts_with('/')
                || link.path.contains([':', '\\'])
            {
                return Err(Error::Config(ConfigIssue::Link(key.clone())).at(SHARED));
            }
        }
        for (key, check) in &s.checks {
            if !valid_id(key)
                || check.description.trim().is_empty()
                || check.command.first().is_none_or(|v| v.trim().is_empty())
            {
                return Err(Error::Config(ConfigIssue::Check(key.clone())).at(SHARED));
            }
        }
        Ok(())
    }
}

impl Config {
    // A linked workspace contributes exactly one shared marker. Its local settings,
    // links and cards have no role in the caller's identity or authorization.
    pub(crate) fn linked_id(dir: &Directory) -> Result<String> {
        Ok(Shared::load(dir)?.0.id)
    }
    pub fn load(dir: &Directory) -> Result<Self> {
        let (shared, exclude, stamp) = Shared::load(dir)?;
        Self::with_local(dir, shared, exclude, stamp)
    }

    pub(crate) fn initial(dir: &Directory, id: &str, name: &str) -> Result<Self> {
        let shared = Shared::new(id, name);
        shared.validate_identity()?;
        Self::revised(dir, shared)
    }

    pub(crate) fn revised(dir: &Directory, shared: Shared) -> Result<Self> {
        let exclude = patterns(&shared.exclude, SHARED)?;
        let stamp = Sha256::digest(shared.encode()?.as_bytes()).into();
        Self::with_local(dir, shared, exclude, stamp)
    }

    fn with_local(
        dir: &Directory,
        shared: Shared,
        mut exclude: Vec<Pattern>,
        shared_stamp: Stamp,
    ) -> Result<Self> {
        let (local, local_stamp): (Local, Option<Stamp>) = match settings(dir, LOCAL) {
            Ok((settings, stamp)) => (settings, Some(stamp)),
            Err(e) if e.missing() => (Local::default(), None),
            Err(e) => return Err(e),
        };
        exclude.extend(patterns(&local.exclude, LOCAL)?);
        for (key, path) in &local.links {
            if !valid_id(key) || !location(path) {
                return Err(Error::Config(ConfigIssue::LocalLink(key.clone())).at(LOCAL));
            }
        }
        for (key, path) in &local.repositories {
            if !valid_id(key) || !location(path) {
                return Err(Error::Config(ConfigIssue::LocalRepository(key.clone())).at(LOCAL));
            }
        }
        Ok(Self {
            id: WorkspaceId(shared.id),
            name: shared.name,
            description: shared.description,
            repositories: shared.repositories,
            links: shared.links,
            checks: shared.checks,
            local,
            exclude,
            shared_stamp,
            local_stamp,
        })
    }
    pub fn allow(&self, relative: &str) -> Result<()> {
        for part in relative
            .split('/')
            .filter(|s| !matches!(*s, "" | "." | ".."))
        {
            if self.exclude.iter().any(|p| p.matches(part)) {
                return Err(Error::Excluded);
            }
        }
        Ok(())
    }
    pub(crate) fn has_exclusions(&self) -> bool {
        !self.exclude.is_empty()
    }
}

#[derive(Debug, PartialEq, Eq)]
enum Token {
    Star,
    Any,
    Literal(char),
    Class {
        negated: bool,
        ranges: Vec<(char, char)>,
    },
}

#[derive(Debug, PartialEq, Eq)]
struct Pattern(Vec<Token>);

impl Pattern {
    // Match exactly one name with case-sensitive glob syntax. Backslash escapes are
    // forbidden by the Kit schema, and '^' negates a bracket expression.
    fn parse(pattern: &str) -> Result<Self> {
        if pattern.trim().is_empty()
            || matches!(pattern, "." | "..")
            || pattern.contains(['/', '\\'])
        {
            return Err(Error::InvalidConfig);
        }
        let mut chars = pattern.chars().peekable();
        let mut tokens = Vec::new();
        while let Some(c) = chars.next() {
            tokens.push(match c {
                '*' => Token::Star,
                '?' => Token::Any,
                '[' => {
                    let negated = chars.next_if_eq(&'^').is_some();
                    let mut ranges = Vec::new();
                    loop {
                        let lo = chars.next().ok_or(Error::InvalidConfig)?;
                        if lo == ']' && !ranges.is_empty() {
                            break;
                        }
                        if matches!(lo, ']' | '-') {
                            return Err(Error::InvalidConfig);
                        }
                        let hi = if chars.next_if_eq(&'-').is_some() {
                            chars
                                .next()
                                .filter(|c| !matches!(c, ']' | '-'))
                                .ok_or(Error::InvalidConfig)?
                        } else {
                            lo
                        };
                        ranges.push((lo, hi));
                    }
                    Token::Class { negated, ranges }
                }
                c => Token::Literal(c),
            });
        }
        Ok(Self(tokens))
    }
    fn matches(&self, mut input: &str) -> bool {
        let mut tokens = self.0.as_slice();
        let mut star = None;
        while let Some(c) = input.chars().next() {
            let matched = match tokens.first() {
                Some(Token::Star) => {
                    tokens = &tokens[1..];
                    star = Some((tokens, input));
                    continue;
                }
                Some(Token::Any) => true,
                Some(Token::Literal(want)) => *want == c,
                Some(Token::Class { negated, ranges }) => {
                    *negated != ranges.iter().any(|(lo, hi)| *lo <= c && c <= *hi)
                }
                None => false,
            };
            if matched {
                tokens = &tokens[1..];
                input = &input[c.len_utf8()..];
            } else if let Some((rest, prior)) = star {
                let Some(previous) = prior.chars().next() else {
                    return false;
                };
                input = &prior[previous.len_utf8()..];
                tokens = rest;
                star = Some((tokens, input));
            } else {
                return false;
            }
        }
        tokens.iter().all(|t| matches!(t, Token::Star))
    }
}

#[cfg(test)]
mod tests {
    use super::Pattern;

    #[test]
    fn single_name_patterns_handle_classes_backtracking_and_unicode() {
        for (pattern, accepted, rejected) in [
            ("p[0-3x]?", "px中", "p4a"),
            ("[^a-c]稿", "初稿", "b稿"),
            ("[!a]", "!", "b"),
            ("*ab*ab?", "zzababcab1", "zzabab"),
            ("?文*", "中文件", "文件"),
            ("[一-龥]*.md", "来源.md", "source.md"),
            ("**[a-z]**", "a", "A"),
            ("*.md", "TASK.md", "TASK.MD"),
        ] {
            let p = Pattern::parse(pattern).unwrap();
            assert!(p.matches(accepted), "{pattern} {accepted}");
            assert!(!p.matches(rejected), "{pattern} {rejected}");
        }
        for bad in [
            "", " ", ".", "..", "/", "a\\b", "[]", "[^]", "[a-]", "[-b]", "[x", "*[",
        ] {
            assert!(Pattern::parse(bad).is_err(), "{bad}");
        }
    }
}
