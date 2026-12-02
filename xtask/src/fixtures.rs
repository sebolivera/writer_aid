//! `cargo xtask fixtures`: golden fixtures are only ever added (ADR 0014).
//!
//! Each fixture pinned in `RELEASED` must be tracked, and every one of its files must equal
//! the commit that first added the fixture. Each pin must equal the first pin that history
//! holds for that name. Needs the full git history: a shallow clone fails.

mod git;

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use crate::failure::Failure;
use crate::gate::{Verdict, single};

/// The folder of the fixtures, relative to the root.
const FOLDER: &str = "crates/app/fixtures/golden";
/// The file pinning every released fixture in `RELEASED`.
const CODE: &str = "crates/app/src/tests/golden.rs";

/// Runs the command.
pub(crate) fn run(_args: &[String]) -> Result<(), Failure> {
    single("fixtures", check)
}

/// The gate.
pub(crate) fn check() -> Result<Verdict, Failure> {
    audit(&crate::util::root()).map_err(|why| Failure::new("fixtures", &why))?;
    Ok(Verdict::Pass)
}

/// Checks the repository at `root`; the error lists everything wrong.
pub(crate) fn audit(root: &Path) -> Result<(), String> {
    git::full_history(root)?;
    let text = std::fs::read_to_string(root.join(CODE))
        .map_err(|error| format!("cannot read {CODE}: {error}"))?;
    let pinned = pins(&text).ok_or_else(|| format!("no `RELEASED` list in {CODE}"))?;
    let mut wrong = Vec::new();
    for (name, first) in first_pins(root)? {
        match pinned.get(&name) {
            Some(pin) if *pin == first => {},
            Some(_) => wrong.push(format!("the pin of {name} changed in `RELEASED`")),
            None => wrong.push(format!("{name} was removed from `RELEASED`")),
        }
    }
    for name in pinned.keys() {
        wrong.extend(fixture(root, name)?);
    }
    if wrong.is_empty() {
        Ok(())
    } else {
        Err(format!(
            "fixtures are only ever added (docs/guides/change-the-vault-format.md): {}",
            wrong.join("; ")
        ))
    }
}

/// The fixtures and pins listed in `RELEASED` in the text of [`CODE`].
fn pins(text: &str) -> Option<BTreeMap<String, String>> {
    let (_, list) = text.split_once("const RELEASED")?;
    let (list, _) = list.split_once("];")?;
    let (_, list) = list.split_once('=')?;
    let quoted: Vec<&str> = list.split('"').skip(1).step_by(2).collect();
    if !quoted.len().is_multiple_of(2) {
        return None;
    }
    let pairs = quoted.chunks(2).filter_map(|pair| match pair {
        [name, pin] => Some(((*name).to_owned(), (*pin).to_owned())),
        _ => None,
    });
    Some(pairs.collect())
}

/// The first pin each fixture ever had, oldest commit first.
fn first_pins(root: &Path) -> Result<BTreeMap<String, String>, String> {
    let mut first = BTreeMap::new();
    for commit in git::commits_touching(root, CODE, false)? {
        let Some(old) = git::show(root, &commit, CODE)? else {
            continue;
        };
        for (name, pin) in pins(&String::from_utf8_lossy(&old)).unwrap_or_default() {
            first.entry(name).or_insert(pin);
        }
    }
    Ok(first)
}

/// What is wrong with the released fixture `name`.
fn fixture(root: &Path, name: &str) -> Result<Vec<String>, String> {
    let folder = format!("{FOLDER}/{name}/");
    let untracked = git::untracked(root, &folder)?;
    let Some(added) = git::commits_touching(root, &folder, true)?
        .into_iter()
        .next()
    else {
        return Ok(vec![format!(
            "{name} is pinned but was never committed: commit its files with the pin"
        )]);
    };
    let mut wrong: Vec<String> = untracked
        .iter()
        .map(|path| format!("{path} is not tracked: commit it, or remove it"))
        .collect();
    let then: BTreeSet<String> = git::files_at(root, &added, &folder)?.into_iter().collect();
    let now: BTreeSet<String> = git::files_on_disk(root, &folder).into_iter().collect();
    for path in then.union(&now) {
        let old = git::show(root, &added, path)?;
        let new = std::fs::read(root.join(path)).ok();
        if old != new {
            wrong.push(format!("{path} differs from commit {added}"));
        }
    }
    let manifest = format!("{FOLDER}/MANIFEST.sha256");
    let lines = |bytes: Option<Vec<u8>>| -> Vec<String> {
        let text = String::from_utf8_lossy(&bytes.unwrap_or_default()).into_owned();
        let mine = text
            .lines()
            .filter(|line| line.contains(&format!("  {name}/")));
        mine.map(str::to_owned).collect()
    };
    if lines(git::show(root, &added, &manifest)?) != lines(std::fs::read(root.join(&manifest)).ok())
    {
        wrong.push(format!(
            "the manifest lines of {name} differ from commit {added}"
        ));
    }
    Ok(wrong)
}

#[cfg(test)]
mod tests;
