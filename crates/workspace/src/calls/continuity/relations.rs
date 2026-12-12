//! Relationships that cannot be right as they stand: both ends the same page, or an end
//! in the trash or gone. Opened from the end that is still here.

use wa_api::{Finding, FindingKind, Why};
use wa_domain::{Page, PageId, Relation};

use super::{Scan, finding};
use crate::state::State;
use crate::text::title_key;

/// Every odd relationship, by the title of the page it opens.
pub(super) fn odd(scan: &Scan<'_>) -> Vec<Finding> {
    let state = scan.state;
    let mut found: Vec<(&Page, Finding)> = state
        .relations
        .values()
        .filter_map(|relation| one(state, relation))
        .collect();
    found.sort_by_cached_key(|(page, finding)| (title_key(page), finding.key.clone()));
    found.into_iter().map(|(_, finding)| finding).collect()
}

fn one<'a>(state: &'a State, relation: &Relation) -> Option<(&'a Page, Finding)> {
    let live = |id: PageId| {
        state
            .pages
            .get(&id)
            .filter(|page| page.meta.trashed.is_none())
    };
    let (page, why, other) = if relation.from == relation.to {
        (live(relation.from)?, Why::SamePage, None)
    } else {
        match (live(relation.from), live(relation.to)) {
            (Some(_), Some(_)) | (None, None) => return None,
            (Some(page), None) => (page, gone(state, relation.to), Some(relation.to)),
            (None, Some(page)) => (page, gone(state, relation.from), Some(relation.from)),
        }
    };
    let key = format!("relation:{}", relation.id);
    let mut found = finding(state, FindingKind::Relationship, page, key);
    found.why = Some(why);
    found.other = other
        .and_then(|id| state.pages.get(&id))
        .map(|end| state.summary(end));
    found.name = if page.id == relation.from {
        relation.label.clone()
    } else {
        relation.back.clone()
    };
    Some((page, found))
}

/// Why the end `id` is not usable: in the trash, or not here at all.
fn gone(state: &State, id: PageId) -> Why {
    if state.pages.contains_key(&id) {
        Why::Trashed
    } else {
        Why::NoPage
    }
}
