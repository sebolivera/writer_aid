//! Fuzzy search over titles and aliases.

use wa_domain::PageId;

use crate::fuzzy::score;
use crate::index::{Entry, Index};
use crate::norm::Norm;

/// One fuzzy title hit.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TitleMatch {
    /// The matching page.
    pub id: PageId,
    /// The alias that matched better than the title, if any.
    pub alias: Option<String>,
    /// Higher is better.
    pub score: u32,
    /// Byte ranges inside the shown text (the alias if set, else the title).
    pub ranges: Vec<(u32, u32)>,
}

fn best(query: &Norm, id: PageId, entry: &Entry) -> Option<TitleMatch> {
    let mut top = score(query, &entry.title).map(|(s, p)| (s, p, None, &entry.title));
    for (alias, norm) in entry.doc.aliases.iter().zip(&entry.aliases) {
        if let Some((s, p)) = score(query, norm)
            && top.as_ref().is_none_or(|t| s > t.0)
        {
            top = Some((s, p, Some(alias.clone()), norm));
        }
    }
    top.map(|(score, positions, alias, norm)| TitleMatch {
        id,
        alias,
        score,
        ranges: norm.ranges(&positions),
    })
}

/// Best-first title matches, at most `limit`.
pub(crate) fn search(index: &Index, query: &str, limit: usize) -> Vec<TitleMatch> {
    let query = Norm::new(query.trim());
    if query.chars.is_empty() || limit == 0 {
        return Vec::new();
    }
    let mut hits: Vec<(TitleMatch, &str)> = index
        .docs
        .iter()
        .filter_map(|(id, e)| best(&query, *id, e).map(|m| (m, e.doc.title.as_str())))
        .collect();
    hits.sort_by(|a, b| {
        b.0.score
            .cmp(&a.0.score)
            .then_with(|| a.1.cmp(b.1))
            .then_with(|| a.0.id.cmp(&b.0.id))
    });
    hits.into_iter().take(limit).map(|h| h.0).collect()
}
