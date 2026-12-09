//! The relationship form, seen from the page on screen: pure state, no view.
//!
//! The writer fills in the other page, what it is to this page (`role`) and what this
//! page is to it (`reverse`). A stored relationship keeps its own direction: this page may
//! be either end.

use wa_api::{RelationDraft, RelationRow};
use wa_domain::{PageId, RELATION_PAIRS, RelationId};

/// What the form holds while the writer edits.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Form {
    /// The relationship being changed, or none for a new one.
    pub id: Option<RelationId>,
    /// The relationship as the writer first saw it, for a change.
    pub base: Option<RelationDraft>,
    /// The page on screen.
    pub page: Option<PageId>,
    /// The page at the other end, once picked.
    pub other: Option<PageId>,
    /// What the other page is to this one, such as "sister of".
    pub role: String,
    /// What this page is to the other one.
    pub reverse: String,
    /// A free note.
    pub note: String,
}

impl Form {
    /// A new relationship of `page`.
    pub fn new(page: PageId) -> Self {
        Self {
            page: Some(page),
            ..Self::default()
        }
    }

    /// A change to the relationship `row` of `page`.
    pub fn edit(page: PageId, row: &RelationRow) -> Self {
        let draft = &row.draft;
        let (role, reverse) = if draft.to == Some(page) {
            (draft.label.clone(), draft.back.clone())
        } else {
            (draft.back.clone(), draft.label.clone())
        };
        Self {
            id: Some(row.id),
            base: Some(draft.clone()),
            page: Some(page),
            other: Some(row.other),
            role,
            reverse,
            note: draft.note.clone(),
        }
    }

    /// Fills in a ready-made pair: the other page is `role` to this one.
    pub fn choose(&mut self, role: &str) {
        if let Some(reverse) = reverse_of(role) {
            role.clone_into(&mut self.role);
            reverse.clone_into(&mut self.reverse);
        }
    }

    /// Why it cannot be saved yet, in plain words; `None` when it can.
    pub fn problem(&self) -> Option<&'static str> {
        if self.other.is_none() {
            Some("Pick the other page.")
        } else if self.other == self.page {
            Some("A page cannot relate to itself.")
        } else if self.role.trim().is_empty() || self.reverse.trim().is_empty() {
            Some("Say how they relate, both ways.")
        } else {
            None
        }
    }

    /// The relationship to save, in its stored direction: a new one goes from the other
    /// page to this one. Story days are not edited here: a change keeps those it started
    /// from (reserved for the story calendar, ADR 0017).
    pub fn draft(&self) -> RelationDraft {
        let this_is_to = self.base.as_ref().is_none_or(|base| base.to == self.page);
        let (from, to, label, back) = if this_is_to {
            (self.other, self.page, &self.role, &self.reverse)
        } else {
            (self.page, self.other, &self.reverse, &self.role)
        };
        let base = self.base.as_ref();
        RelationDraft {
            from,
            to,
            label: label.trim().to_owned(),
            back: back.trim().to_owned(),
            note: self.note.clone(),
            start: base.and_then(|base| base.start),
            end: base.and_then(|base| base.end),
        }
    }
}

/// Every ready-made label, each direction once, in the order of [`RELATION_PAIRS`].
pub fn choices() -> Vec<&'static str> {
    let mut all = Vec::new();
    for pair in RELATION_PAIRS {
        for label in <[&str; 2]>::from(pair) {
            if !all.contains(&label) {
                all.push(label);
            }
        }
    }
    all
}

/// The label that answers `role` in a ready-made pair.
fn reverse_of(role: &str) -> Option<&'static str> {
    RELATION_PAIRS.iter().find_map(|(one, other)| {
        if *one == role {
            Some(*other)
        } else {
            (*other == role).then_some(*one)
        }
    })
}

#[cfg(test)]
mod tests;
