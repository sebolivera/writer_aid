//! Merging the details a writer changed into the details a page has now.

use std::collections::BTreeSet;

use wa_api::EditableMeta;
use wa_domain::{FieldKey, Page};

/// Takes from `mine` only what differs from `base`; everything else comes from `current`.
/// True if a value changed on both sides, to different values: `mine` wins there.
pub(super) fn merge(
    base: &EditableMeta,
    mine: EditableMeta,
    current: &EditableMeta,
) -> (EditableMeta, bool) {
    let mut clash = false;
    let mut merged = EditableMeta {
        title: pick(&base.title, mine.title, &current.title, &mut clash),
        status: pick(&base.status, mine.status, &current.status, &mut clash),
        synopsis: pick(&base.synopsis, mine.synopsis, &current.synopsis, &mut clash),
        tags: pick(&base.tags, mine.tags, &current.tags, &mut clash),
        aliases: pick(&base.aliases, mine.aliases, &current.aliases, &mut clash),
        fields: current.fields.clone(),
        story_date: pick(
            &base.story_date,
            mine.story_date,
            &current.story_date,
            &mut clash,
        ),
    };
    let keys: BTreeSet<&FieldKey> = base.fields.keys().chain(mine.fields.keys()).collect();
    for key in keys {
        let of = |meta: &EditableMeta| meta.fields.get(key).cloned();
        let wanted = mine.fields.get(key).cloned();
        match pick(&of(base), wanted, &of(current), &mut clash) {
            Some(value) => merged.fields.insert(key.clone(), value),
            None => merged.fields.remove(key),
        };
    }
    (merged, clash)
}

/// Puts `details` into `page`.
pub(super) fn put(page: &mut Page, details: EditableMeta) {
    page.meta.title = details.title;
    page.meta.status = details.status;
    page.meta.synopsis = details.synopsis;
    page.meta.tags = details.tags;
    page.meta.aliases = details.aliases;
    page.meta.fields = details.fields;
    page.meta.story_date = details.story_date;
}

fn pick<T: Clone + PartialEq>(base: &T, mine: T, current: &T, clash: &mut bool) -> T {
    if mine == *base || mine == *current {
        return current.clone();
    }
    *clash |= current != base;
    mine
}
