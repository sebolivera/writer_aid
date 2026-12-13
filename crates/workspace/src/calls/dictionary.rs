//! `dictionary.get`, `dictionary.add`, `dictionary.clear`: the words added to the spelling
//! dictionary, on a hidden page of kind `dictionary` (ADR 0022).
//!
//! Every live dictionary page counts: conflict copies from two devices merge as the union of
//! their words, except words added before the newest Clear any copy carries (trashed copies
//! included), so a stale device never brings cleared words back.

mod list;

use wa_api::ApiError;
use wa_api::saving::CONFLICT_TAG;
use wa_domain::{Page, PageId, builtin};

use self::list::WordList;
use super::organize::trash;
use super::pages::save;
use crate::ctx::Ctx;
use crate::state::{State, blank_meta, fresh, invalid, kind_key};

/// Title of the dictionary page, for builds that list it.
const TITLE: &str = "Spelling dictionary";
/// Most words kept; the dictionary refuses more.
pub(crate) const MAX_WORDS: usize = 5000;
/// Longest word accepted, in characters.
const MAX_CHARS: usize = 64;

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

/// Every added word from the live dictionary pages, after the newest Clear of any page.
fn all(state: &State) -> WordList {
    let mut merged = WordList::default();
    let dictionaries = state
        .pages
        .values()
        .filter(|page| page.meta.kind.as_str() == builtin::DICTIONARY);
    for page in dictionaries {
        let mut list = WordList::parse(&page.body);
        if page.meta.trashed.is_some() {
            list.words.clear();
        }
        merged.merge(&list);
    }
    merged
}

/// `dictionary.get`: the added words, sorted.
pub(crate) fn get(state: &State) -> Vec<String> {
    all(state).sorted()
}

/// Writes `list` to the first dictionary page, made when there is none.
fn write(cx: &mut Ctx<'_>, list: &WordList) -> Result<(), ApiError> {
    let first = pages(cx.state).first().map(|page| page.id);
    if let Some(id) = first {
        return save(cx, id, true, |page| page.body = list.body());
    }
    let meta = blank_meta(kind_key(builtin::DICTIONARY)?, TITLE.to_owned(), cx.now);
    cx.put_page(Page {
        id: fresh()?,
        meta,
        body: list.body(),
        extra: wa_domain::Extra::new(),
    })
}

/// `dictionary.add`: keeps `word` on the first dictionary page (made when there is none),
/// with the words of any copies folded in.
pub(crate) fn add(cx: &mut Ctx<'_>, word: &str) -> Result<Vec<String>, ApiError> {
    let word = word.trim();
    if word.is_empty() || word.chars().count() > MAX_CHARS || word.contains(['\n', '\r', '\t']) {
        return Err(invalid(
            "a dictionary word is one line of at most 64 characters",
        ));
    }
    let mut list = all(cx.state);
    if list.words.contains_key(word) {
        return Ok(list.sorted());
    }
    if list.words.len() >= MAX_WORDS {
        return Err(invalid("the dictionary is full"));
    }
    list.add(word, cx.now);
    write(cx, &list)?;
    Ok(get(cx.state))
}

/// `dictionary.clear`: empties the first dictionary page and stamps it with the time of the
/// Clear, then trashes every other copy, so no hidden copy is left behind.
pub(crate) fn clear(cx: &mut Ctx<'_>) -> Result<Vec<String>, ApiError> {
    let mut list = all(cx.state);
    list.clear(cx.now);
    write(cx, &list)?;
    let copies: Vec<PageId> = pages(cx.state).iter().skip(1).map(|page| page.id).collect();
    for id in copies {
        trash(cx, id)?;
    }
    Ok(get(cx.state))
}
