//! The page on screen: what was loaded, the metadata as edited, opening and flushing.

use core::time::Duration;
use std::collections::BTreeMap;

use leptos::prelude::{
    GetUntracked, GetValue, RwSignal, Set, SetValue, StoredValue, TimeoutHandle, Update,
    UpdateValue, WithUntracked, WithValue, set_timeout_with_handle,
};
use leptos::task::spawn_local;
use wa_api::{ApiError, EditableMeta, GetPage, PageView};
use wa_domain::{Page, PageId};

use super::editor::EditorRef;
use super::{lastopen, saver};
use crate::state::AppState;

/// How long text edits of the metadata wait before they are saved.
const META_DELAY: Duration = Duration::from_millis(700);

/// Everything the page screen knows about its page. Each field is a cheap handle.
#[derive(Clone, Copy, Debug)]
pub struct PageState {
    /// The page shown, once loaded.
    pub id: RwSignal<Option<PageId>>,
    /// What `page.get` answered for it.
    pub view: RwSignal<Option<PageView>>,
    /// Title, status, synopsis, tags, aliases and sheet values, as edited.
    pub meta: RwSignal<EditableMeta>,
    /// Words in the body.
    pub words: RwSignal<u32>,
    /// The page asked for is not there.
    pub missing: RwSignal<bool>,
    /// Loading and saving in progress.
    pub pending: Pending,
}

/// What the page screen waits for: a page, a cursor position, a delayed save.
#[derive(Clone, Copy, Debug)]
pub struct Pending {
    /// The page asked for last, to drop answers that come too late.
    wanted: StoredValue<Option<PageId>>,
    /// Where to put the cursor once the text is in (`?at=`).
    at: StoredValue<Option<u32>>,
    /// The pending save of text edits to the metadata.
    timer: StoredValue<Option<TimeoutHandle>>,
}

impl PageState {
    /// Nothing loaded yet; owned by the calling component.
    pub fn new() -> Self {
        Self {
            id: RwSignal::new(None),
            view: RwSignal::new(None),
            meta: RwSignal::new(blank()),
            words: RwSignal::new(0),
            missing: RwSignal::new(false),
            pending: Pending {
                wanted: StoredValue::new(None),
                at: StoredValue::new(None),
                timer: StoredValue::new(None),
            },
        }
    }

    /// Loads page `id` (saving first what the editor holds for the page before it); `at`
    /// puts the cursor at that byte offset and focuses the text.
    pub fn open(self, app: AppState, editor: EditorRef, id: PageId, at: Option<u32>) {
        self.flush(app, editor);
        self.pending.wanted.set_value(Some(id));
        self.pending.at.set_value(at);
        spawn_local(async move {
            let reply = app.call(&GetPage { id }).await;
            if self.pending.wanted.try_get_value() != Some(Some(id)) {
                return;
            }
            match reply {
                Ok(view) => self.show(app, editor, view),
                Err(ApiError::NotFound) => {
                    self.flush(app, editor);
                    self.id.set(None);
                    self.view.set(None);
                    self.missing.set(true);
                },
                Err(error) => app.toasts.error(&error),
            }
        });
    }

    /// Puts a loaded page on screen; the same page again (after a restore) replaces the text.
    fn show(self, app: AppState, editor: EditorRef, view: PageView) {
        let id = view.page.id;
        if self.id.get_untracked() != Some(id) {
            self.flush(app, editor);
        }
        saver::loaded(id, &view.page.body, view.page.meta.updated);
        self.meta.set(editable(&view.page));
        self.words.set(view.words);
        self.missing.set(false);
        self.id.set(Some(id));
        self.view.set(Some(view));
        let at = self.pending.at.with_value(|at| at.unwrap_or(0));
        lastopen::remember(app, id, at);
        self.reveal(editor);
    }

    /// Puts the loaded text into the editor, and the cursor where `?at=` asked; nothing
    /// until both the page and the editor are there.
    pub fn reveal(self, editor: EditorRef) {
        if !editor.is_mounted() {
            return;
        }
        let Some(Some(body)) = self
            .view
            .try_with_untracked(|view| view.as_ref().map(|v| v.page.body.clone()))
        else {
            return;
        };
        editor.show(&body);
        if let Some(offset) = self.pending.at.try_update_value(Option::take).flatten() {
            editor.cursor_to(offset);
            editor.focus();
        }
    }

    /// Saves what waits for the page on screen: the editor's text, delayed metadata edits.
    pub fn flush(self, app: AppState, editor: EditorRef) {
        let Some(Some(id)) = self.id.try_get_untracked() else {
            return;
        };
        if let Some(text) = editor.text() {
            saver::body(app, id, text);
        }
        let pending = self.pending.timer.try_update_value(Option::take).flatten();
        if let Some(timer) = pending {
            timer.clear();
            self.save_meta(app);
        }
    }

    /// Changes the metadata on screen; text edits are saved after a pause, choices at once.
    pub fn edit(self, app: AppState, delayed: bool, change: impl FnOnce(&mut EditableMeta)) {
        self.meta.update(change);
        if let Some(timer) = self.pending.timer.try_update_value(Option::take).flatten() {
            timer.clear();
        }
        if delayed {
            let timer = set_timeout_with_handle(move || self.save_meta(app), META_DELAY).ok();
            self.pending.timer.set_value(timer);
        } else {
            self.save_meta(app);
        }
    }

    fn save_meta(self, app: AppState) {
        self.pending.timer.set_value(None);
        let (Some(Some(id)), Some(meta)) =
            (self.id.try_get_untracked(), self.meta.try_get_untracked())
        else {
            return;
        };
        saver::meta(app, id, meta);
    }
}

impl Default for PageState {
    fn default() -> Self {
        Self::new()
    }
}

/// The metadata a writer edits, as stored on `page`.
pub fn editable(page: &Page) -> EditableMeta {
    EditableMeta {
        title: page.meta.title.clone(),
        status: page.meta.status,
        synopsis: page.meta.synopsis.clone(),
        tags: page.meta.tags.clone(),
        aliases: page.meta.aliases.clone(),
        fields: page.meta.fields.clone(),
    }
}

const fn blank() -> EditableMeta {
    EditableMeta {
        title: String::new(),
        status: None,
        synopsis: String::new(),
        tags: Vec::new(),
        aliases: Vec::new(),
        fields: BTreeMap::new(),
    }
}
