//! Native Agent Skills. Only read frontmatter. Never descend into a package.
use crate::{
    CapabilityKind, CheckIssue, Directory, Issue, Result, Workspace,
    discovery::{Candidate, Catalog, Metadata},
    domain, valid_id,
};
use serde_yaml_ng::{Mapping, Value};
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read};
use unicode_normalization::UnicodeNormalization;

const MAX_DESCRIPTION_CHARS: usize = 1024;

// Comparison only. Never use this string to construct a path or check exclusions.
pub(crate) fn normalized(name: &str) -> String {
    name.nfkc().collect()
}

fn standard_name(name: &str) -> bool {
    (1..=64).contains(&name.chars().count())
        && !name.starts_with('-')
        && !name.ends_with('-')
        && !name.contains("--")
        && name == name.to_lowercase()
        && name.chars().all(|c| c == '-' || c.is_alphanumeric())
}

pub(crate) fn candidates(ws: &Workspace, catalog: &mut Catalog, domains: &[String]) {
    // Legacy IDs stay addressable. Report naming differences on the original file.
    let scan = ws.scan_by("skills", |id| {
        valid_id(id) || standard_name(&normalized(id))
    });
    let start = catalog.entries.len();
    catalog.issues.extend(scan.issues);
    for id in scan.names {
        let path = format!("skills/{id}/SKILL.md");
        let key = normalized(&id);
        let domain = if key.starts_with("common-") {
            ""
        } else {
            domain::prefix(&key, domains)
                .map(|(name, _)| name)
                .unwrap_or_default()
        }
        .to_owned();
        catalog.add(
            ws,
            Candidate {
                kind: CapabilityKind::Skill,
                id,
                path,
                domain,
            },
            None,
        );
    }

    // Only visible entries participate. A protected package must not reveal
    // itself through a collision with an otherwise visible ID.
    let mut first = HashMap::new();
    for item in &catalog.entries[start..] {
        match first.entry(normalized(&item.id)) {
            std::collections::hash_map::Entry::Vacant(slot) => {
                slot.insert(Some(&item.path));
            }
            std::collections::hash_map::Entry::Occupied(mut slot) => {
                if let Some(path) = slot.get_mut().take() {
                    catalog.issues.push(Issue::AmbiguousSkill(path.clone()));
                }
                catalog
                    .issues
                    .push(Issue::AmbiguousSkill(item.path.clone()));
            }
        }
    }
}

// Bound even an unterminated first line. Preserve indentation, quotes and block scalars.
fn header(dir: &Directory, name: &str) -> Result<Option<Mapping>> {
    const LIMIT: u64 = 1 << 20;
    let mut input = BufReader::with_capacity(4096, dir.reader(name)?.take(LIMIT + 1));
    let mut bytes = Vec::new();
    loop {
        let start = bytes.len();
        if input.read_until(b'\n', &mut bytes)? == 0 || bytes.len() as u64 > LIMIT {
            return Ok(None);
        }
        let line = &bytes[start..];
        let line = line.strip_suffix(b"\n").unwrap_or(line);
        let line = line.strip_suffix(b"\r").unwrap_or(line);
        let delimiter = line.trim_ascii_end() == b"---";
        if start == 0 && !delimiter {
            return Ok(None);
        }
        if start > 0 && delimiter {
            return Ok(parse_header(&bytes[..start]));
        }
    }
}

fn scalar(value: &Value) -> bool {
    matches!(
        value,
        Value::String(_) | Value::Bool(_) | Value::Number(_) | Value::Null
    )
}

fn parse_header(bytes: &[u8]) -> Option<Mapping> {
    let mut fields: Mapping = serde_yaml_ng::from_slice(bytes).ok()?;
    // The reference parser reads scalars as text. Ask the YAML reader for
    // original spellings (e.g. 0x10 or 1.00) only when it inferred another type.
    // Decode each such field independently so a malformed sibling cannot
    // change its spelling or cause a second, spurious diagnostic.
    macro_rules! preserve_text {
        ($key:ident) => {
            if let Some(value) = fields.get_mut(stringify!($key))
                && scalar(value)
                && !value.is_string()
            {
                #[derive(serde::Deserialize)]
                struct Field {
                    $key: String,
                }
                let raw: Field = serde_yaml_ng::from_slice(bytes).ok()?;
                *value = Value::String(raw.$key);
            }
        };
    }
    preserve_text!(name);
    preserve_text!(description);
    preserve_text!(compatibility);
    Some(fields)
}

fn optional_fields(fields: &Mapping) -> bool {
    fields.keys().all(|key| {
        matches!(
            key.as_str(),
            Some(
                "name" | "description" | "license" | "compatibility" | "allowed-tools" | "metadata"
            )
        )
    }) && ["license", "allowed-tools"]
        .iter()
        .all(|key| fields.get(*key).is_none_or(scalar))
        && fields.get("compatibility").is_none_or(|v| {
            v.as_str()
                .is_some_and(|s| !s.trim().is_empty() && s.chars().count() <= 500)
        })
        && fields.get("metadata").is_none_or(|v| {
            v.as_mapping()
                .is_some_and(|map| map.iter().all(|(key, value)| scalar(key) && scalar(value)))
        })
}

pub(crate) fn metadata(ws: &Workspace, entry: &Candidate) -> Result<Metadata> {
    let mut data = Metadata::default();
    let Some(fields) = ws.inspect_entry(&entry.path, header)? else {
        data.problems.push(CheckIssue::SkillMetadata);
        return Ok(data);
    };
    let key = normalized(&entry.id);
    let name = fields.get("name").and_then(Value::as_str);
    if !standard_name(&key) || name.is_none_or(|name| normalized(name.trim()) != key) {
        data.problems.push(CheckIssue::SkillName);
    }
    match fields.get("description").and_then(Value::as_str) {
        Some(text) if !text.trim().is_empty() && text.chars().count() <= MAX_DESCRIPTION_CHARS => {
            data.description = text.trim().into()
        }
        _ => data.problems.push(CheckIssue::SkillDescription {
            max_chars: MAX_DESCRIPTION_CHARS,
        }),
    }
    if !optional_fields(&fields) {
        data.problems.push(CheckIssue::SkillMetadata);
    }
    Ok(data)
}
