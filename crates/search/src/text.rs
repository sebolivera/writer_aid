//! Full-text search over the inverted index.

use std::collections::BTreeMap;
use std::ops::Bound;

use wa_domain::{KindKey, PageId};

use crate::index::Index;
use crate::snippet::build;
use crate::words::words;

/// One full-text hit.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TextMatch {
    /// The matching page.
    pub id: PageId,
    /// Higher is better.
    pub score: u32,
    /// Excerpt of the body around the first hit.
    pub snippet: String,
    /// Byte ranges of hits inside `snippet`.
    pub ranges: Vec<(u32, u32)>,
}

const TITLE_BOOST: u32 = 10;

fn scores_for(index: &Index, word: &str, prefix: bool) -> BTreeMap<PageId, u32> {
    let mut out: BTreeMap<PageId, u32> = BTreeMap::new();
    let lists = if prefix {
        index
            .postings
            .range::<str, _>((Bound::Included(word), Bound::Unbounded))
            .take_while(|(k, _)| k.starts_with(word))
            .map(|(_, v)| v)
            .collect()
    } else {
        index.postings.get(word).into_iter().collect::<Vec<_>>()
    };
    for list in lists {
        for &(id, p) in list {
            let s = p
                .body
                .saturating_add(if p.in_title { TITLE_BOOST } else { 0 });
            let slot = out.entry(id).or_default();
            *slot = slot.saturating_add(s);
        }
    }
    out
}

fn intersect(index: &Index, query: &[String]) -> BTreeMap<PageId, u32> {
    let mut acc: Option<BTreeMap<PageId, u32>> = None;
    for (i, word) in query.iter().enumerate() {
        let found = scores_for(index, word, i + 1 == query.len());
        let next: BTreeMap<PageId, u32> = match acc {
            None => found,
            Some(prev) => prev
                .into_iter()
                .filter_map(|(id, s)| found.get(&id).map(|f| (id, s.saturating_add(*f))))
                .collect(),
        };
        if next.is_empty() {
            return next;
        }
        acc = Some(next);
    }
    acc.unwrap_or_default()
}

/// Best-first matches containing every query word (the last as a prefix).
pub(crate) fn search(
    index: &Index,
    query: &str,
    kinds: &[KindKey],
    limit: usize,
) -> Vec<TextMatch> {
    let query: Vec<String> = words(query).map(|w| w.2.into_owned()).collect();
    if query.is_empty() || limit == 0 {
        return Vec::new();
    }
    let mut hits: Vec<(u32, &str, PageId)> = intersect(index, &query)
        .into_iter()
        .filter_map(|(id, s)| index.docs.get(&id).map(|e| (s, e)))
        .filter(|(_, e)| kinds.is_empty() || kinds.contains(&e.doc.kind))
        .map(|(s, e)| (s, e.doc.title.as_str(), e.doc.id))
        .collect();
    hits.sort_by(|a, b| {
        b.0.cmp(&a.0)
            .then_with(|| a.1.cmp(b.1))
            .then_with(|| a.2.cmp(&b.2))
    });
    hits.into_iter()
        .take(limit)
        .filter_map(|(score, _, id)| {
            let body = &index.docs.get(&id)?.doc.body;
            let (snippet, ranges) = build(body, &query);
            Some(TextMatch {
                id,
                score,
                snippet,
                ranges,
            })
        })
        .collect()
}
