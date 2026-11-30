//! The save queue itself: what waits, what each body save is based on, which call goes next.

use std::collections::BTreeMap;

use wa_api::{EditableMeta, SaveBodySince, SaveMeta};
use wa_domain::{PageId, Timestamp};

/// One save call.
#[derive(Debug, PartialEq, Eq)]
pub enum Job {
    /// The text of a page.
    Body(SaveBodySince),
    /// The metadata of a page.
    Meta(SaveMeta),
}

impl Job {
    /// The page the call saves.
    pub const fn id(&self) -> PageId {
        match self {
            Self::Body(call) => call.id,
            Self::Meta(call) => call.id,
        }
    }
}

/// Changes waiting to be sent, newest per page.
#[derive(Debug, Default)]
pub struct Queue {
    /// A call is on its way.
    busy: bool,
    bodies: BTreeMap<PageId, String>,
    metas: BTreeMap<PageId, EditableMeta>,
    /// The `updated` each page had when loaded, then after its last save.
    bases: BTreeMap<PageId, Timestamp>,
    /// The body last queued or loaded, to skip saves that change nothing.
    known: Option<(PageId, String)>,
}

impl Queue {
    /// Records page `id` as just loaded with `body`, last updated at `updated`.
    pub fn loaded(&mut self, id: PageId, body: &str, updated: Timestamp) {
        self.known = Some((id, body.to_owned()));
        self.bases.insert(id, updated);
    }

    /// Queues `text` for page `id`; `false` if it is the text last queued or loaded.
    pub fn body(&mut self, id: PageId, text: String) -> bool {
        let same = self
            .known
            .as_ref()
            .is_some_and(|(page, known)| *page == id && *known == text);
        if !same {
            self.known = Some((id, text.clone()));
            self.bodies.insert(id, text);
        }
        !same
    }

    /// Queues `meta` for page `id`.
    pub fn meta(&mut self, id: PageId, meta: EditableMeta) {
        self.metas.insert(id, meta);
    }

    /// Whether anything waits to be sent.
    pub fn waiting(&self) -> bool {
        !self.bodies.is_empty() || !self.metas.is_empty()
    }

    /// Takes the next call to send (bodies first) and marks the queue busy.
    pub fn take(&mut self) -> Option<Job> {
        if self.busy {
            return None;
        }
        let job = if let Some((id, body)) = self.bodies.pop_first() {
            let base = self.bases.get(&id).copied();
            Job::Body(SaveBodySince { id, body, base })
        } else {
            let (id, meta) = self.metas.pop_first()?;
            Job::Meta(SaveMeta { id, meta })
        };
        self.busy = true;
        Some(job)
    }

    /// Whether nothing is on its way and nothing waits.
    pub fn idle(&self) -> bool {
        !self.busy && !self.waiting()
    }

    /// Records that the call on its way came back; `true` if more waits.
    pub fn done(&mut self) -> bool {
        self.busy = false;
        self.waiting()
    }

    /// Records that a call for page `id` saved it at `updated`.
    pub fn saved(&mut self, id: PageId, updated: Timestamp) {
        self.bases.insert(id, updated);
    }

    /// Puts a failed change back, unless a newer one for the same page is waiting.
    pub fn requeue(&mut self, job: Job) {
        match job {
            Job::Body(call) => {
                self.bodies.entry(call.id).or_insert(call.body);
            },
            Job::Meta(call) => {
                self.metas.entry(call.id).or_insert(call.meta);
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn page(n: u8) -> PageId {
        PageId::from_bytes([n; 16])
    }

    fn body_of(job: Option<Job>) -> SaveBodySince {
        match job {
            Some(Job::Body(call)) => call,
            other => panic!("expected a body save, got {other:?}"),
        }
    }

    #[test]
    fn a_body_save_is_based_on_the_loaded_time_then_the_last_save() {
        let mut queue = Queue::default();
        queue.loaded(page(1), "a", Timestamp::from_millis(10));
        assert!(queue.body(page(1), "ab".to_owned()), "queued");
        let first = body_of(queue.take());
        assert_eq!(first.base, Some(Timestamp::from_millis(10)), "loaded base");
        queue.done();
        queue.saved(page(1), Timestamp::from_millis(20));
        assert!(queue.body(page(1), "abc".to_owned()), "queued again");
        let second = body_of(queue.take());
        assert_eq!(second.base, Some(Timestamp::from_millis(20)), "saved base");
    }

    #[test]
    fn unchanged_text_is_not_queued() {
        let mut queue = Queue::default();
        queue.loaded(page(1), "a", Timestamp::from_millis(1));
        assert!(!queue.body(page(1), "a".to_owned()), "same as loaded");
        assert!(!queue.waiting(), "nothing waits");
    }

    #[test]
    fn a_page_never_loaded_saves_without_a_base() {
        let mut queue = Queue::default();
        assert!(queue.body(page(2), "x".to_owned()), "queued");
        assert_eq!(body_of(queue.take()).base, None, "no base");
    }

    #[test]
    fn one_call_at_a_time_bodies_first() {
        let mut queue = Queue::default();
        queue.meta(
            page(1),
            EditableMeta {
                title: "T".to_owned(),
                status: None,
                synopsis: String::new(),
                tags: Vec::new(),
                aliases: Vec::new(),
                fields: BTreeMap::new(),
            },
        );
        queue.body(page(1), "x".to_owned());
        let first = queue.take();
        assert!(matches!(first, Some(Job::Body(_))), "body first");
        assert_eq!(queue.take(), None, "busy");
        queue.done();
        let second = queue.take();
        assert!(matches!(second, Some(Job::Meta(_))), "then meta");
        assert_eq!(second.map(|job| job.id()), Some(page(1)), "same page");
    }

    #[test]
    fn a_failed_save_comes_back_unless_a_newer_one_waits() {
        let mut queue = Queue::default();
        queue.body(page(1), "old".to_owned());
        let failed = queue.take();
        queue.done();
        queue.body(page(1), "new".to_owned());
        if let Some(job) = failed {
            queue.requeue(job);
        }
        assert_eq!(body_of(queue.take()).body, "new", "newest kept");
        queue.done();
        queue.body(page(3), "lost".to_owned());
        let lost = queue.take();
        queue.done();
        if let Some(job) = lost {
            queue.requeue(job);
        }
        assert!(queue.waiting(), "requeued");
    }
}
