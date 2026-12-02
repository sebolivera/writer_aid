//! The page screen without its pixels: what it shows, its queue, and the page it is on.

use wa_api::saving::{Job, SaveQueue, Showing};
use wa_api::{EditableMeta, GetPage, PageView, RefreshPage};
use wa_domain::{FieldKey, FieldValue, PageId};
use wa_workspace::demo_page_id;

use super::Device;
use super::lineage::PAGE;

/// What the page screen shows, and the real save queue behind it.
#[derive(Default)]
pub(crate) struct Editor {
    pub(crate) queue: SaveQueue,
    pub(crate) text: String,
    pub(crate) form: EditableMeta,
    /// The page opened last; the demo page [`PAGE`] until another one is opened.
    page: Option<PageId>,
}

impl Editor {
    /// Opens the page, as after following a link to it.
    pub(crate) fn open(device: &Device) -> Self {
        let mut editor = Self::default();
        editor.reopen(device);
        editor
    }

    /// The page on screen: the one opened, or where its changes moved since.
    pub(crate) fn id(&self) -> PageId {
        self.queue
            .page(self.page.unwrap_or_else(|| demo_page_id(PAGE)))
    }

    /// Opens page `id` instead, as after following a link.
    pub(crate) fn switch(&mut self, device: &Device, id: PageId) -> bool {
        self.page = Some(id);
        self.reopen(device)
    }

    /// Leaves the page and opens it again. A page gone here leaves the screen as it was,
    /// as the UI does; true if the writer is told that both versions stay.
    pub(crate) fn reopen(&mut self, device: &Device) -> bool {
        self.queue.close();
        let id = self.id();
        device
            .ask(&GetPage { id })
            .is_ok_and(|view| self.show(&view))
    }

    /// Looks for a newer version, as after a sync round; true if the writer is told that
    /// both stay.
    pub(crate) fn refresh(&mut self, device: &Device) -> bool {
        let id = self.id();
        device
            .ask(&RefreshPage { id })
            .is_ok_and(|view| self.show(&view))
    }

    fn show(&mut self, view: &PageView) -> bool {
        let meta = EditableMeta::of(&view.page.meta);
        let Showing { body, meta, clash } = self.queue.load(view.page.id, &view.page.body, &meta);
        self.text = body;
        self.form = meta;
        clash
    }

    /// Types, without saving yet.
    pub(crate) fn type_text(&mut self, text: &str) {
        text.clone_into(&mut self.text);
        self.queue.body(self.id(), text.to_owned());
    }

    /// Changes the synopsis, without saving yet.
    pub(crate) fn type_synopsis(&mut self, text: &str) {
        text.clone_into(&mut self.form.synopsis);
        self.queue.meta(self.id(), self.form.clone());
    }

    /// Replaces the tags and sets the sheet value `note`, without saving yet.
    pub(crate) fn type_tags(&mut self, tag: &str) {
        self.form.tags = vec![tag.to_owned()];
        let key = FieldKey::new("note").unwrap();
        let value = FieldValue::Text(format!("{tag} note"));
        self.form.fields.insert(key, value);
        self.queue.meta(self.id(), self.form.clone());
    }

    /// Sends what waits, as the UI does after every change and after an unlock.
    pub(crate) fn pump(&mut self, device: &Device) {
        self.queue.retry();
        while let Some(job) = self.queue.take() {
            if !self.send(device, &job) {
                return;
            }
        }
    }

    /// Sends one call taken from the queue and hands back its answer, as the UI does when
    /// it comes back; true if more can go. A save that moved takes the screen with it.
    pub(crate) fn send(&mut self, device: &Device, job: &Job) -> bool {
        let reply = match job {
            Job::Body(call) => device.ask(call),
            Job::Meta(call) => device.ask(&**call),
        };
        match reply {
            Ok(saved) => self.queue.finished_with(job, &saved),
            Err(_) => self.queue.finished(job, false),
        }
    }
}
