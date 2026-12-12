//! `continuity.list`: possible continuity problems, worked out in memory from the pages,
//! their story dates and the relationships. One rule per module; nothing is stored.

mod dates;
mod links;
mod lives;
mod relations;

use wa_api::saving::CONFLICT_TAG;
use wa_api::{Finding, FindingKind};
use wa_domain::{Page, PageId, StoryCalendar, builtin};

use super::story::calendar;
use crate::state::State;
use crate::tree;

/// The tag that marks a scene told out of story order on purpose.
pub(crate) const FLASHBACK_TAG: &str = "flashback";

/// What every rule reads: binder order and the calendar, worked out once.
pub(super) struct Scan<'a> {
    state: &'a State,
    /// Live binder pages, in binder order.
    binder: Vec<&'a Page>,
    calendar: StoryCalendar,
}

/// Every finding, by kind, each kind in binder (or title) order.
pub(crate) fn list(state: &State) -> Vec<Finding> {
    let mut order = Vec::new();
    tree::flatten(&tree::binder(state), &mut order);
    let scan = Scan {
        state,
        binder: order.iter().filter_map(|id| state.pages.get(id)).collect(),
        calendar: calendar(state),
    };
    let mut found = links::dangling(&scan);
    found.extend(dates::undated(&scan));
    found.extend(lives::outside_lives(&scan));
    found.extend(dates::out_of_order(&scan));
    found.extend(relations::odd(&scan));
    found
}

impl Scan<'_> {
    /// Binder scenes holding a story date, in binder order.
    fn dated_scenes(&self) -> impl Iterator<Item = &Page> {
        self.binder
            .iter()
            .copied()
            .filter(|page| is_scene(page) && page.meta.story_date.is_some())
    }
}

/// A finding with only its kind, page and key set.
fn finding(state: &State, kind: FindingKind, page: &Page, key: String) -> Finding {
    Finding {
        kind,
        severity: kind.severity(),
        page: state.summary(page),
        at: None,
        other: None,
        why: None,
        name: String::new(),
        when: String::new(),
        other_when: String::new(),
        excerpt: None,
        key,
    }
}

/// A key made of a rule's name and ids, never of text.
fn key(rule: &str, ids: &[PageId]) -> String {
    let mut key = rule.to_owned();
    for id in ids {
        key.push(':');
        key.push_str(&id.to_string());
    }
    key
}

fn is_scene(page: &Page) -> bool {
    page.meta.kind.as_str() == builtin::SCENE
}

/// Whether `page` is another version kept by sync (tag `conflict`).
fn is_copy(page: &Page) -> bool {
    page.meta.tags.iter().any(|tag| tag == CONFLICT_TAG)
}

/// Whether the writer marked `page` as a flashback (tag `flashback`, any case).
fn is_flashback(page: &Page) -> bool {
    page.meta
        .tags
        .iter()
        .any(|tag| tag.trim().eq_ignore_ascii_case(FLASHBACK_TAG))
}

fn offset(at: usize) -> u32 {
    u32::try_from(at).unwrap_or(u32::MAX)
}
