//! What the page screen does with the editor's events: save, remember the cursor, follow
//! and create links, open web links, add words to the vault's spelling dictionary, fill
//! link cards.

use std::rc::Rc;

use leptos::prelude::GetUntracked;
use leptos::task::spawn_local;
use wa_api::{ApiError, CreatePage, OpenLink, PeekPage};
use wa_domain::{KindKey, PageId, builtin};

use super::editor::{EditorEvent, EditorRef};
use super::session::PageState;
use super::{changes, lastopen, saver};
use crate::state::{AppState, Dictionary};

/// Goes to an address inside the app.
pub type Go = Rc<dyn Fn(&str)>;

/// What the page screen answers the editor's events with.
#[derive(Clone, Copy, Debug)]
pub struct Page {
    /// The app.
    pub app: AppState,
    /// The page on screen.
    pub state: PageState,
    /// The vault's spelling dictionary.
    pub dictionary: Dictionary,
    /// The editor that sends the events.
    pub editor: EditorRef,
}

/// Answers one editor event for the page on screen.
pub fn handle(page: &Page, go: &Go, event: EditorEvent) {
    let Page {
        app,
        state,
        dictionary,
        editor,
    } = *page;
    let Some(Some(id)) = state.id.try_get_untracked() else {
        return;
    };
    match event {
        EditorEvent::Change(text) => saver::body(app, id, text),
        EditorEvent::Cursor(offset) => lastopen::remember(app, id, offset),
        EditorEvent::OpenLink(target) => {
            if let Ok(target) = target.parse::<PageId>() {
                go(&format!("/page/{target}"));
            }
        },
        EditorEvent::CreateLink(title) => create_note(app, title),
        EditorEvent::OpenUrl(url) => spawn_local(async move {
            if let Err(error) = app.call(&OpenLink { url }).await {
                app.toasts.error(&error);
            }
        }),
        EditorEvent::AddWord(word) => dictionary.add(app, word),
        EditorEvent::Peek(target) => peek(app, editor, &target),
    }
}

/// Answers a link card with what the page holds; the text stays in memory.
fn peek(app: AppState, editor: EditorRef, target: &str) {
    let Ok(id) = target.parse::<PageId>() else {
        return;
    };
    spawn_local(async move {
        let json = match app.call(&PeekPage { id }).await {
            Ok(peek) => serde_json::to_string(&peek).ok(),
            Err(ApiError::NotFound) => {
                Some(serde_json::json!({"id": id, "gone": true}).to_string())
            },
            Err(_other) => None,
        };
        if let Some(json) = json {
            editor.peek(&json);
        }
    });
}

/// Creates the note a new link points to, and says so.
fn create_note(app: AppState, title: String) {
    let Ok(kind) = KindKey::new(builtin::NOTE) else {
        return;
    };
    let call = CreatePage {
        kind,
        title,
        parent: None,
        after: None,
    };
    spawn_local(async move {
        match app.call(&call).await {
            Ok(_page) => {
                app.toasts
                    .show(format!("Created “{}” as a note", call.title.trim()));
                app.refresh_titles();
                changes::bump();
            },
            Err(error) => app.toasts.error(&error),
        }
    });
}
