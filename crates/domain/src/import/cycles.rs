//! Parent cycles in imported pages (a hand-edited or damaged backup) are cut.

use std::collections::{BTreeMap, BTreeSet};

use crate::ids::PageId;
use crate::page::Page;

/// Drops the parent of the first page (in `pages` order) of each parent cycle, so every
/// page reaches a top page; a page that is its own parent becomes a top page.
pub(super) fn cut(pages: &mut [Page]) {
    let mut parents: BTreeMap<PageId, Option<PageId>> = pages
        .iter()
        .map(|page| (page.id, page.meta.parent))
        .collect();
    for page in pages.iter_mut() {
        if loops(&parents, page.id) {
            page.meta.parent = None;
            parents.insert(page.id, None);
        }
    }
}

/// Whether following parents from `start` comes back to it.
fn loops(parents: &BTreeMap<PageId, Option<PageId>>, start: PageId) -> bool {
    let mut seen = BTreeSet::new();
    let mut next = parents.get(&start).copied().flatten();
    while let Some(id) = next {
        if id == start {
            return true;
        }
        if !seen.insert(id) {
            return false;
        }
        next = parents.get(&id).copied().flatten();
    }
    false
}
