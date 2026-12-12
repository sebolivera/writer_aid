//! `relation.list`, `relation.all`, `relation.save` and `relation.remove` (ADR 0018).

use std::collections::BTreeSet;

use wa_api::{ApiError, RelationDraft, RelationGroup, RelationRow, SaveRelation};
use wa_domain::{Extra, PageId, Relation, RelationId, builtin};

use crate::ctx::Ctx;
use crate::state::{State, fresh, invalid};

/// Longest label, in characters.
const LABEL_MAX: usize = 100;
/// Longest note, in characters.
const NOTE_MAX: usize = 10_000;

/// The relationships of `page`, by the other page's title.
pub(crate) fn list(state: &State, page: PageId) -> Result<Vec<RelationRow>, ApiError> {
    state.page(page)?;
    Ok(rows(state, page))
}

/// Every page with relationships: characters first, then by title.
pub(crate) fn all(state: &State) -> Vec<RelationGroup> {
    let mut ends = BTreeSet::new();
    for relation in state.relations.values().filter(|it| shown(state, it)) {
        ends.extend([relation.from, relation.to]);
    }
    let mut groups: Vec<RelationGroup> = ends
        .into_iter()
        .filter_map(|id| state.pages.get(&id))
        .map(|page| RelationGroup {
            page: page.id,
            title: page.meta.title.clone(),
            kind: page.meta.kind.clone(),
            rows: rows(state, page.id),
        })
        .collect();
    groups.sort_by_cached_key(|group| {
        let character = group.kind.as_str() == builtin::CHARACTER;
        (!character, group.title.to_lowercase(), group.page)
    });
    groups
}

/// Adds or changes a relationship; refuses a change to one that changed since `base`.
pub(crate) fn save(cx: &mut Ctx<'_>, call: SaveRelation) -> Result<RelationId, ApiError> {
    let SaveRelation { id, base, draft } = call;
    let kept = id.and_then(|id| cx.state.relations.get(&id));
    let (from, to) = checked(cx.state, &draft, kept)?;
    let relation = match id {
        Some(id) => {
            let held = cx.state.relations.get(&id).ok_or(ApiError::NotFound)?;
            if base.as_ref() != Some(&draft_of(held)) {
                return Err(invalid("this relationship changed on another device"));
            }
            Relation {
                from,
                to,
                label: draft.label,
                back: draft.back,
                note: draft.note,
                start: draft.start,
                end: draft.end,
                conflict: false,
                updated: cx.now,
                ..held.clone()
            }
        },
        None => Relation {
            id: fresh()?,
            from,
            to,
            label: draft.label,
            back: draft.back,
            note: draft.note,
            start: draft.start,
            end: draft.end,
            conflict: false,
            created: cx.now,
            updated: cx.now,
            extra: Extra::new(),
        },
    };
    let saved = relation.id;
    cx.put_relation(relation)?;
    Ok(saved)
}

/// Removes a relationship for good, leaving its marker.
pub(crate) fn remove(cx: &mut Ctx<'_>, id: RelationId) -> Result<(), ApiError> {
    if !cx.state.relations.contains_key(&id) {
        return Err(ApiError::NotFound);
    }
    cx.remove_relation(id)
}

/// The two pages of a draft, once every rule holds. An end that `kept` already has may
/// be missing or in the trash: relabelling such a relationship is still safe.
fn checked(
    state: &State,
    draft: &RelationDraft,
    kept: Option<&Relation>,
) -> Result<(PageId, PageId), ApiError> {
    let (Some(from), Some(to)) = (draft.from, draft.to) else {
        return Err(invalid("a relationship needs two pages"));
    };
    if from == to {
        return Err(invalid("a page cannot relate to itself"));
    }
    for end in [from, to] {
        let unchanged = kept.is_some_and(|kept| kept.touches(end));
        if !unchanged && state.live(end).is_err() {
            return Err(invalid(
                "a new end must be a page that is here and not in the trash",
            ));
        }
    }
    let labels = [&draft.label, &draft.back];
    if labels.iter().any(|label| label.trim().is_empty()) {
        return Err(invalid("both directions need a label"));
    }
    if labels.iter().any(|label| label.chars().count() > LABEL_MAX) {
        return Err(invalid("a label is too long"));
    }
    if draft.note.chars().count() > NOTE_MAX {
        return Err(invalid("a note is too long"));
    }
    Ok((from, to))
}

/// The editable part of `relation`.
pub(crate) fn draft_of(relation: &Relation) -> RelationDraft {
    RelationDraft {
        from: Some(relation.from),
        to: Some(relation.to),
        label: relation.label.clone(),
        back: relation.back.clone(),
        note: relation.note.clone(),
        start: relation.start,
        end: relation.end,
    }
}

/// Whether a relationship shows: neither page is in the trash.
fn shown(state: &State, relation: &Relation) -> bool {
    let trashed = |id| {
        state
            .pages
            .get(&id)
            .is_some_and(|page| page.meta.trashed.is_some())
    };
    !trashed(relation.from) && !trashed(relation.to)
}

/// The rows of `page`, by the other page's title, then id.
fn rows(state: &State, page: PageId) -> Vec<RelationRow> {
    let mut found: Vec<RelationRow> = state
        .relations
        .values()
        .filter(|relation| shown(state, relation))
        .filter_map(|relation| {
            let (other, role) = relation.seen_from(page)?;
            let held = state.pages.get(&other);
            Some(RelationRow {
                id: relation.id,
                other,
                title: held.map_or_else(String::new, |it| it.meta.title.clone()),
                kind: held.map(|it| it.meta.kind.clone()),
                role: role.to_owned(),
                conflict: relation.conflict,
                draft: draft_of(relation),
            })
        })
        .collect();
    found.sort_by_cached_key(|row| (row.title.to_lowercase(), row.id));
    found
}
