//! One value per page as the writer sees it, and the exact value it was based on.

use std::collections::BTreeMap;

use wa_domain::PageId;

/// What is on screen for one page. Base and value live and wait together.
#[derive(Debug, Default)]
struct Draft<T> {
    /// The exact value last put on screen from the backend, or last saved.
    base: T,
    /// The value on screen.
    now: T,
    /// No save of `now` is known to have succeeded.
    unsaved: bool,
}

/// The drafts of one kind of value, by page.
#[derive(Debug, Default)]
pub(super) struct Drafts<T>(BTreeMap<PageId, Draft<T>>);

impl<T: Clone + Default + PartialEq> Drafts<T> {
    /// Shows `loaded` unless something unsaved is there. Answers what to show, and whether
    /// that hides a version the writer has not seen.
    pub(super) fn load(&mut self, id: PageId, loaded: &T) -> (T, bool) {
        let draft = self.0.entry(id).or_default();
        if draft.unsaved {
            let clash = *loaded != draft.base && *loaded != draft.now;
            return (draft.now.clone(), clash);
        }
        draft.base = loaded.clone();
        draft.now = loaded.clone();
        (loaded.clone(), false)
    }

    /// The writer changed the value; a page never loaded has an empty base, which makes
    /// the backend keep whatever it holds. `false` if nothing changed.
    pub(super) fn change(&mut self, id: PageId, value: T) -> bool {
        let draft = self.0.entry(id).or_default();
        if draft.now == value {
            return false;
        }
        draft.now = value;
        draft.unsaved = true;
        true
    }

    /// A save of exactly `value` succeeded: the only way a save moves the base.
    pub(super) fn saved(&mut self, id: PageId, value: &T) {
        if let Some(draft) = self.0.get_mut(&id) {
            draft.base = value.clone();
            draft.unsaved = draft.now != draft.base;
        }
    }

    /// Forgets what the value is based on, and the value unless it is unsaved.
    pub(super) fn unbase(&mut self, id: PageId) {
        if let Some(draft) = self.0.get_mut(&id) {
            draft.base = T::default();
        }
        if !self.is_unsaved(id) {
            self.0.remove(&id);
        }
    }

    /// The value of page `from` moves to page `to`, changed by `map` as the backend changed
    /// it when it made `to`. A value already there stays.
    pub(super) fn rehome(&mut self, from: PageId, to: PageId, map: impl Fn(&T) -> T) {
        let Some(draft) = self.0.remove(&from) else {
            return;
        };
        self.0.entry(to).or_insert_with(|| Draft {
            base: map(&draft.base),
            now: map(&draft.now),
            unsaved: draft.unsaved,
        });
    }

    /// The value on screen.
    pub(super) fn now(&self, id: PageId) -> Option<&T> {
        self.0.get(&id).map(|draft| &draft.now)
    }

    /// Whether the value of page `id` is unsaved.
    pub(super) fn is_unsaved(&self, id: PageId) -> bool {
        self.0.get(&id).is_some_and(|draft| draft.unsaved)
    }

    /// The page, value and base of everything unsaved.
    pub(super) fn unsaved(&self) -> impl Iterator<Item = (PageId, &T, &T)> {
        let waiting = self.0.iter().filter(|(_, draft)| draft.unsaved);
        waiting.map(|(id, draft)| (*id, &draft.now, &draft.base))
    }

    /// Forgets what is saved, except for the page `shown`.
    pub(super) fn prune(&mut self, shown: Option<PageId>) {
        self.0
            .retain(|id, draft| draft.unsaved || Some(*id) == shown);
    }
}
