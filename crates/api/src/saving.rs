//! The save queue: what the editor and the form show, what each was based on, and which
//! save goes next. Pure, so the app's tests drive the very queue the UI uses.
//!
//! **A base changes in two ways only:** the exact value is put on screen, or a save of
//! that exact value succeeds. Replies to other calls, sync events and reloads never move
//! it, and a failed save keeps its text and base together.
//!
//! A save to a page that is gone (purged on another device) lands in a new page tagged
//! `conflict`; the reply names it, and from then on the queue saves there instead.

mod drafts;
mod rescue;
#[cfg(test)]
mod tests;

use std::collections::{BTreeMap, BTreeSet};

use wa_domain::PageId;

use self::drafts::Drafts;
pub use self::rescue::{CONFLICT_TAG, COPY_SUFFIX, rescued};
use crate::{EditableMeta, SaveBody, SaveMeta, Saved};

/// One save call.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Job {
    /// The text of a page.
    Body(SaveBody),
    /// The metadata of a page.
    Meta(Box<SaveMeta>),
}

impl Job {
    /// The page the call saves.
    pub const fn id(&self) -> PageId {
        match self {
            Self::Body(call) => call.id,
            Self::Meta(call) => call.id,
        }
    }

    const fn key(&self) -> Key {
        (matches!(self, Self::Meta(_)), self.id())
    }
}

/// Whether it is metadata, and the page.
type Key = (bool, PageId);

/// What to put on screen for a page that was just loaded.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Showing {
    /// The text: the writer's own while it is unsaved, else what was loaded.
    pub body: String,
    /// The metadata, by the same rule.
    pub meta: EditableMeta,
    /// Something unsaved stays although the backend now holds another version. Saving
    /// keeps both.
    pub clash: bool,
}

/// Changes waiting to be sent, the newest of each page.
#[derive(Debug, Default)]
pub struct SaveQueue {
    /// A call is on its way.
    busy: bool,
    bodies: Drafts<String>,
    metas: Drafts<EditableMeta>,
    /// The page on screen.
    shown: Option<PageId>,
    /// What failed since the writer last did something; the rest goes first.
    failed: BTreeSet<Key>,
    saves: u64,
    /// Pages that were gone, and the page their changes went to.
    moved: BTreeMap<PageId, PageId>,
}

impl SaveQueue {
    /// Takes in page `id` as just loaded and answers what to show. Unsaved changes are
    /// never replaced. First hand over what the editor holds, and load again if
    /// [`SaveQueue::saves`] grew since the load was sent: the reply may be older.
    pub fn load(&mut self, id: PageId, body: &str, meta: &EditableMeta) -> Showing {
        let id = self.page(id);
        self.shown = Some(id);
        self.prune();
        let (body, text_clash) = self.bodies.load(id, &body.to_owned());
        let (meta, form_clash) = self.metas.load(id, meta);
        Showing {
            body,
            meta,
            clash: text_clash || form_clash,
        }
    }

    /// The text to show for page `id`, if it was loaded or changed.
    pub fn text(&self, id: PageId) -> Option<&str> {
        self.bodies.now(self.page(id)).map(String::as_str)
    }

    /// The page that changes of page `id` go to: `id`, unless it was gone and they moved.
    pub fn page(&self, id: PageId) -> PageId {
        let mut page = id;
        for _hop in 0..=self.moved.len() {
            match self.moved.get(&page) {
                Some(next) => page = *next,
                None => break,
            }
        }
        page
    }

    /// The editor could not show the text of page `id`, so what it holds is based on
    /// nothing known: the next save keeps whatever the backend has.
    pub fn not_shown(&mut self, id: PageId) {
        self.bodies.unbase(self.page(id));
    }

    /// Nothing is on screen any more; saved texts are forgotten.
    pub fn close(&mut self) {
        self.shown = None;
        self.prune();
    }

    /// The writer changed the text of page `id`; `false` if it is the same text.
    pub fn body(&mut self, id: PageId, text: String) -> bool {
        self.failed.clear();
        self.bodies.change(self.page(id), text)
    }

    /// The writer changed the metadata of page `id`; `false` if it is the same.
    pub fn meta(&mut self, id: PageId, meta: EditableMeta) -> bool {
        self.failed.clear();
        self.metas.change(self.page(id), meta)
    }

    /// Tries again what failed.
    pub fn retry(&mut self) {
        self.failed.clear();
    }

    /// Takes the next call to send (bodies first) and marks the queue busy.
    pub fn take(&mut self) -> Option<Job> {
        let job = self.next().filter(|_| !self.busy)?;
        self.busy = true;
        Some(job)
    }

    /// The call on its way came back; `true` if another can be sent. What failed waits
    /// unchanged and never holds up other pages.
    pub fn finished(&mut self, job: &Job, saved: bool) -> bool {
        self.busy = false;
        if saved {
            self.saves = self.saves.wrapping_add(1);
            match job {
                Job::Body(call) => self.bodies.saved(call.id, &call.body),
                Job::Meta(call) => self.metas.saved(call.id, &call.meta),
            }
            self.prune();
        } else {
            self.failed.insert(job.key());
        }
        self.next().is_some()
    }

    /// The call on its way was saved, as `reply` says; `true` if another can be sent. If
    /// its page was gone, what waits for it moves to the page the reply names.
    pub fn finished_with(&mut self, job: &Job, reply: &Saved) -> bool {
        self.finished(job, true);
        if let Some(to) = reply.moved_to.filter(|to| *to != job.id()) {
            let from = job.id();
            self.moved.insert(from, to);
            self.bodies.rehome(from, to, String::clone);
            self.metas.rehome(from, to, rescued);
            if self.shown == Some(from) {
                self.shown = Some(to);
            }
            self.failed.retain(|&(_, id)| id != from);
        }
        self.next().is_some()
    }

    /// Whether the text of page `id` is not known to be saved.
    pub fn unsaved_text(&self, id: PageId) -> bool {
        self.bodies.is_unsaved(self.page(id))
    }

    /// Whether a change of page `id` is not known to be saved.
    pub fn unsaved(&self, id: PageId) -> bool {
        let id = self.page(id);
        self.bodies.is_unsaved(id) || self.metas.is_unsaved(id)
    }

    /// Whether any change is not known to be saved.
    pub fn waiting(&self) -> bool {
        self.bodies.unsaved().next().is_some() || self.metas.unsaved().next().is_some()
    }

    /// Whether nothing is on its way and nothing waits.
    pub fn idle(&self) -> bool {
        !self.busy && !self.waiting()
    }

    /// How many saves succeeded.
    pub const fn saves(&self) -> u64 {
        self.saves
    }

    fn next(&self) -> Option<Job> {
        let body = self
            .bodies
            .unsaved()
            .find(|(id, ..)| !self.failed.contains(&(false, *id)));
        if let Some((id, body, base)) = body {
            return Some(Job::Body(SaveBody {
                id,
                body: body.clone(),
                base: base.clone(),
            }));
        }
        let meta = self
            .metas
            .unsaved()
            .find(|(id, ..)| !self.failed.contains(&(true, *id)));
        let (id, meta, base) = meta?;
        Some(Job::Meta(Box::new(SaveMeta {
            id,
            meta: meta.clone(),
            base: base.clone(),
        })))
    }

    fn prune(&mut self) {
        self.bodies.prune(self.shown);
        self.metas.prune(self.shown);
    }
}
