//! The name harvester: capitalised names and phrases that come back across the manuscript.
//!
//! A name is a run of up to four capitalised words on one line (`Port Elder`), cut by
//! punctuation, links and lowercase words. Leading and trailing stop words go (`Then`,
//! `The`, `Le`); all-caps words (`TK`) and heading lines (`# …`) are skipped; a possessive
//! or an elision (`Iris's`, `l’Archive`) leaves the bare name. An occurrence is
//! sentence-initial when only quotes or dashes stand between it and the start of a line or
//! a `.`, `!`, `?`, `…`, `:` or `;`: a word seen only there is not a name.

mod scan;
mod stop;

use std::collections::{BTreeMap, BTreeSet};

pub use self::scan::Found;
use self::scan::runs;
use self::stop::is_stop;

/// Most words in one name.
const MAX_WORDS: usize = 4;
/// Examples kept per name.
const EXAMPLES: usize = 2;

/// A name that came back often enough.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Harvested {
    /// The name as written.
    pub name: String,
    /// Times it appears.
    pub count: u32,
    /// Times it appears not at the start of a sentence.
    pub inner: u32,
    /// Bodies it appears in.
    pub bodies: u32,
    /// Where it appears first, in different bodies when it can.
    pub examples: Vec<Found>,
}

/// Names in `bodies` seen at least `min` times, once at least inside a sentence; most first.
///
/// Stop words and `known` names (titles and aliases, any case) are left out, and so is a
/// single word that is part of a known name.
pub fn harvest_names(bodies: &[&str], known: &[String], min: u32) -> Vec<Harvested> {
    let known_names: BTreeSet<String> = known
        .iter()
        .map(|name| name.trim().to_lowercase())
        .collect();
    let known_words: BTreeSet<String> = known_names
        .iter()
        .flat_map(|name| {
            name.split_whitespace()
                .map(str::to_owned)
                .collect::<Vec<_>>()
        })
        .collect();
    let mut seen = Vec::new();
    for (index, body) in bodies.iter().enumerate() {
        runs(body, index, MAX_WORDS, |name, found| {
            let folded = name.to_lowercase();
            let single = !folded.contains(' ');
            let common = is_stop(&folded) || known_words.contains(&folded);
            if !(known_names.contains(&folded) || single && common) {
                seen.push((name.to_owned(), found));
            }
        });
    }
    drop_sentence_openers(bodies, &mut seen);
    let mut kept: Vec<Harvested> = tally(seen)
        .into_iter()
        .filter(|name| name.count >= min && name.inner > 0)
        .collect();
    kept.sort_by(|a, b| {
        b.count
            .cmp(&a.count)
            .then(b.bodies.cmp(&a.bodies))
            .then_with(|| a.name.cmp(&b.name))
    });
    kept
}

/// `Later Odalys Pell` at a sentence start becomes `Odalys Pell` when that name is seen
/// inside a sentence elsewhere: its first word was only capitalised by the sentence.
fn drop_sentence_openers(bodies: &[&str], seen: &mut [(String, Found)]) {
    let inner: BTreeSet<String> = seen
        .iter()
        .filter(|(_, found)| !found.initial)
        .map(|(name, _)| name.clone())
        .collect();
    for (name, found) in seen.iter_mut().filter(|(_, found)| found.initial) {
        let Some((first, rest)) = name.split_once(' ') else {
            continue;
        };
        if !inner.contains(rest) {
            continue;
        }
        let text = bodies
            .get(found.body)
            .and_then(|body| body.get(found.start..found.end));
        let tail = text
            .and_then(|text| text.get(first.len()..))
            .unwrap_or_default();
        found.start = found.end - tail.trim_start().len();
        found.initial = false;
        *name = rest.to_owned();
    }
}

/// Every name with its counts and first examples, in name order.
fn tally(seen: Vec<(String, Found)>) -> Vec<Harvested> {
    let mut tally: BTreeMap<String, (Harvested, Option<usize>)> = BTreeMap::new();
    for (name, found) in seen {
        let (entry, last) = tally
            .entry(name)
            .or_insert_with_key(|name| (empty(name), None));
        entry.count = entry.count.saturating_add(1);
        entry.inner = entry.inner.saturating_add(u32::from(!found.initial));
        if *last != Some(found.body) {
            *last = Some(found.body);
            entry.bodies = entry.bodies.saturating_add(1);
            if entry.examples.len() < EXAMPLES {
                entry.examples.push(found);
            }
        }
    }
    tally.into_values().map(|(name, _)| name).collect()
}

fn empty(name: &str) -> Harvested {
    Harvested {
        name: name.to_owned(),
        count: 0,
        inner: 0,
        bodies: 0,
        examples: Vec::new(),
    }
}

#[cfg(test)]
mod tests;
