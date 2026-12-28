//! Native Agent Skills. Only read frontmatter. Never descend into a package.
use crate::{
    CapabilityKind, CheckIssue, Directory, Result, Workspace,
    discovery::{Candidate, Catalog, Metadata},
    domain, valid_id,
};
use serde_yaml_ng::{Mapping, Value};
use std::io::{BufRead, BufReader, Read};

fn standard_name(name: &str) -> bool {
    (1..=64).contains(&name.chars().count())
        && !name.starts_with('-')
        && !name.ends_with('-')
        && !name.contains("--")
        && name
            .chars()
            .all(|c| c == '-' || (c.is_alphanumeric() && !c.is_uppercase()))
}

pub(crate) fn candidates(ws: &Workspace, catalog: &mut Catalog, domains: &[String]) {
    // Legacy IDs stay addressable. Report naming differences on the original file.
    let scan = ws.scan_by("skills", |id| standard_name(id) || valid_id(id));
    catalog.issues.extend(scan.issues);
    for id in scan.names {
        let path = format!("skills/{id}/SKILL.md");
        let domain = if id.starts_with("common-") {
            ""
        } else {
            domain::prefix(&id, domains)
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
        );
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
            return Ok(serde_yaml_ng::from_slice(&bytes[..start]).ok());
        }
    }
}

fn optional_fields(fields: &Mapping) -> bool {
    ["license", "allowed-tools"]
        .iter()
        .all(|key| fields.get(*key).is_none_or(Value::is_string))
        && fields.get("compatibility").is_none_or(|v| {
            v.as_str()
                .is_some_and(|s| !s.trim().is_empty() && s.chars().count() <= 500)
        })
        && fields.get("metadata").is_none_or(|v| {
            v.as_mapping().is_some_and(|map| {
                map.iter()
                    .all(|(key, value)| key.is_string() && value.is_string())
            })
        })
}

pub(crate) fn metadata(ws: &Workspace, entry: &Candidate) -> Result<Metadata> {
    let mut data = Metadata::default();
    let Some(fields) = ws.inspect_entry(&entry.path, header)? else {
        data.problems.push(CheckIssue::SkillMetadata);
        return Ok(data);
    };
    if !standard_name(&entry.id) || fields.get("name").and_then(Value::as_str) != Some(&entry.id) {
        data.problems.push(CheckIssue::SkillName);
    }
    match fields.get("description").and_then(Value::as_str) {
        Some(text) if !text.trim().is_empty() && text.chars().count() <= 1024 => {
            data.description = text.trim().into()
        }
        _ => data.problems.push(CheckIssue::Description),
    }
    if !optional_fields(&fields) {
        data.problems.push(CheckIssue::SkillMetadata);
    }
    Ok(data)
}
