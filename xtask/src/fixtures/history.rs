//! Every commit reachable from HEAD, against each of its parents, with nothing simplified.
//!
//! Each released fixture file, the fixture's manifest lines and its pin may be added by one
//! commit only, and never changed or removed after. A merge may only take a version that
//! one of its other parents already holds.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use super::{CODE, FOLDER, MANIFEST, git, pins};

/// What a commit holds of the fixtures: blob ids by path, the manifest and the pins.
struct Held {
    files: BTreeMap<String, String>,
    manifest: String,
    pins: BTreeMap<String, String>,
}

/// What history says.
pub(super) struct Past {
    /// The first pin of every fixture ever pinned, oldest commit first.
    pub(super) first_pins: BTreeMap<String, String>,
    /// The first commit holding files of each fixture.
    pub(super) added: BTreeMap<String, String>,
    /// Every commit that broke the rule, and how.
    pub(super) wrong: Vec<String>,
}

/// Reads the whole history and checks every commit against each of its parents.
pub(super) fn walk(root: &Path) -> Result<Past, String> {
    let commits = git::commits(root)?;
    let held = read(root, &commits)?;
    let mut past = Past {
        first_pins: BTreeMap::new(),
        added: BTreeMap::new(),
        wrong: Vec::new(),
    };
    for (id, _) in &commits {
        for (name, pin) in held.get(id).map(|this| &this.pins).into_iter().flatten() {
            past.first_pins
                .entry(name.clone())
                .or_insert_with(|| pin.clone());
        }
    }
    let names: BTreeSet<&String> = past.first_pins.keys().collect();
    let mut adders: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for (id, parents) in &commits {
        let now = held.get(id).map_or_default(|this| keys(this, &names));
        let before: Vec<BTreeMap<String, String>> = parents
            .iter()
            .map(|parent| held.get(parent).map_or_default(|that| keys(that, &names)))
            .collect();
        for fixture in now.keys().filter_map(|key| fixture_of(key)) {
            past.added.entry(fixture).or_insert_with(|| id.clone());
        }
        judge(id, &now, &before, &mut adders, &mut past.wrong);
    }
    for (key, by) in adders.into_iter().filter(|(_, by)| by.len() > 1) {
        let by: Vec<&str> = by.iter().map(|id| short(id)).collect();
        past.wrong.push(format!(
            "{key} was added by more than one commit ({})",
            by.join(", ")
        ));
    }
    Ok(past)
}

/// What each commit holds of the fixtures, the manifest and `RELEASED`.
fn read(root: &Path, commits: &[git::Commit]) -> Result<BTreeMap<String, Held>, String> {
    let mut texts: BTreeMap<String, String> = BTreeMap::new();
    let mut held = BTreeMap::new();
    for (id, _) in commits {
        let mut files = git::blobs(root, id, &[FOLDER, CODE])?;
        let mut text = |path: &str| -> Result<String, String> {
            let Some(blob) = files.get(path) else {
                return Ok(String::new());
            };
            if !texts.contains_key(blob) {
                let bytes = git::blob(root, blob)?;
                texts.insert(blob.clone(), String::from_utf8_lossy(&bytes).into_owned());
            }
            Ok(texts.get(blob).cloned().unwrap_or_default())
        };
        let pins = pins(&text(CODE)?).unwrap_or_default();
        let manifest = text(MANIFEST)?;
        files.retain(|path, _| path != CODE && path != MANIFEST);
        held.insert(
            id.clone(),
            Held {
                files,
                manifest,
                pins,
            },
        );
    }
    Ok(held)
}

/// Checks one commit against its parents: only a single parentless change may add a key,
/// and a merge may only take what another parent holds.
fn judge(
    id: &str,
    now: &BTreeMap<String, String>,
    before: &[BTreeMap<String, String>],
    adders: &mut BTreeMap<String, BTreeSet<String>>,
    wrong: &mut Vec<String>,
) {
    let empty = BTreeMap::new();
    let parents: Vec<&BTreeMap<String, String>> = if before.is_empty() {
        vec![&empty]
    } else {
        before.iter().collect()
    };
    let all: BTreeSet<&String> = now
        .keys()
        .chain(parents.iter().flat_map(|p| p.keys()))
        .collect();
    for key in all {
        let mine = now.get(key);
        for (index, parent) in parents.iter().enumerate() {
            let theirs = parent.get(key);
            if mine == theirs {
                continue;
            }
            let taken = mine.is_some()
                && parents
                    .iter()
                    .enumerate()
                    .any(|(other, held)| other != index && held.get(key) == mine);
            if parents.len() == 1 && theirs.is_none() {
                adders.entry(key.clone()).or_default().insert(id.to_owned());
            } else if !taken {
                wrong.push(format!("commit {} changes or removes {key}", short(id)));
            }
        }
    }
}

/// The keys of the released fixtures `names` in `held`, with a value that changes whenever
/// they do.
fn keys(held: &Held, names: &BTreeSet<&String>) -> BTreeMap<String, String> {
    let mut found = BTreeMap::new();
    for name in names {
        let folder = format!("{FOLDER}/{name}/");
        for (path, blob) in held.files.range(folder.clone()..) {
            if !path.starts_with(&folder) {
                break;
            }
            found.insert(path.clone(), blob.clone());
        }
        let mine = format!("  {name}/");
        let lines: Vec<&str> = held
            .manifest
            .lines()
            .filter(|line| line.contains(&mine))
            .collect();
        if !lines.is_empty() {
            found.insert(format!("the manifest lines of {name}"), lines.join("\n"));
        }
        if let Some(pin) = held.pins.get(*name) {
            found.insert(format!("the pin of {name}"), pin.clone());
        }
    }
    found
}

/// The fixture a file key belongs to.
fn fixture_of(key: &str) -> Option<String> {
    let inside = key.strip_prefix(FOLDER)?.strip_prefix('/')?;
    inside.split_once('/').map(|(name, _)| name.to_owned())
}

/// The first characters of a commit id, enough to find it.
fn short(id: &str) -> &str {
    id.get(..12).unwrap_or(id)
}
