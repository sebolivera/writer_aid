//! `dictionary.get`, `dictionary.add`, `dictionary.clear`: the words added to the spelling
//! dictionary, on a hidden page of kind `dictionary` (ADR 0022).
//!
//! Every live dictionary page counts: conflict copies from two devices merge as the union of
//! their words, so no added word is ever lost to a conflict.

use std::collections::BTreeSet;

use wa_api::ApiError;
use wa_api::saving::CONFLICT_TAG;
use wa_domain::{Page, builtin};

use super::pages::save;
use crate::ctx::Ctx;
use crate::state::{State, blank_meta, fresh, invalid, kind_key};

/// Title of the dictionary page, for builds that list it.
const TITLE: &str = "Spelling dictionary";
/// First paragraph of the page; the words follow, one per line, after a blank line.
const HEADER: &str = "Words added to the spelling dictionary, one per line. Writer Aid \
keeps this page hidden. Please keep it.";
/// Most words kept; the dictionary refuses more.
pub(crate) const MAX_WORDS: usize = 5000;
/// Longest word accepted, in characters.
const MAX_CHARS: usize = 64;

/// The words on a dictionary page's body.
pub(crate) fn parse(body: &str) -> BTreeSet<String> {
    let words = body.split_once("\n\n").map_or("", |(_, rest)| rest);
    words
        .lines()
        .map(str::trim)
        .filter(|word| !word.is_empty())
        .map(str::to_owned)
        .collect()
}

/// The body of a dictionary page holding `words`.
pub(crate) fn body(words: &BTreeSet<String>) -> String {
    let list: Vec<&str> = words.iter().map(String::as_str).collect();
    format!("{HEADER}\n\n{}", list.join("\n"))
}

/// Live dictionary pages, the one written to first: not a copy, oldest, lowest id.
fn pages(state: &State) -> Vec<&Page> {
    let mut found: Vec<&Page> = state
        .pages
        .values()
        .filter(|page| page.meta.trashed.is_none())
        .filter(|page| page.meta.kind.as_str() == builtin::DICTIONARY)
        .collect();
    let copy = |page: &Page| page.meta.tags.iter().any(|tag| tag == CONFLICT_TAG);
    found.sort_by_key(|page| (copy(page), page.meta.created, page.id));
    found
}

/// Every added word, from every live dictionary page.
fn all(state: &State) -> BTreeSet<String> {
    pages(state)
        .iter()
        .flat_map(|page| parse(&page.body))
        .collect()
}

/// `dictionary.get`: the added words, sorted.
pub(crate) fn get(state: &State) -> Vec<String> {
    all(state).into_iter().collect()
}

/// `dictionary.add`: keeps `word` on the first dictionary page (made when there is none),
/// with the words of any copies folded in.
pub(crate) fn add(cx: &mut Ctx<'_>, word: &str) -> Result<Vec<String>, ApiError> {
    let word = word.trim();
    if word.is_empty() || word.chars().count() > MAX_CHARS || word.contains(['\n', '\r']) {
        return Err(invalid(
            "a dictionary word is one line of at most 64 characters",
        ));
    }
    let mut words = all(cx.state);
    if !words.insert(word.to_owned()) {
        return Ok(get(cx.state));
    }
    if words.len() > MAX_WORDS {
        return Err(invalid("the dictionary is full"));
    }
    let first = pages(cx.state).first().map(|page| page.id);
    if let Some(id) = first {
        save(cx, id, true, |page| page.body = body(&words))?;
    } else {
        let meta = blank_meta(kind_key(builtin::DICTIONARY)?, TITLE.to_owned(), cx.now);
        cx.put_page(Page {
            id: fresh()?,
            meta,
            body: body(&words),
            extra: wa_domain::Extra::new(),
        })?;
    }
    Ok(get(cx.state))
}

/// `dictionary.clear`: empties every live dictionary page.
pub(crate) fn clear(cx: &mut Ctx<'_>) -> Result<Vec<String>, ApiError> {
    let ids: Vec<_> = pages(cx.state).iter().map(|page| page.id).collect();
    for id in ids {
        save(cx, id, true, |page| page.body = body(&BTreeSet::new()))?;
    }
    Ok(get(cx.state))
}
