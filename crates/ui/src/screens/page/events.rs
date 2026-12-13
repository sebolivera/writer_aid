//! What the page screen does with the editor's events: save, remember the cursor, follow
//! and create links, open web links, add words to the vault's spelling dictionary.

use std::rc::Rc;

use leptos::prelude::GetUntracked;
use leptos::task::spawn_local;
use wa_api::{CreatePage, OpenLink};
use wa_domain::{KindKey, PageId, builtin};

use super::editor::EditorEvent;
use super::session::PageState;
use super::{changes, lastopen, saver};
use crate::state::{AppState, Dictionary};

/// Goes to an address inside the app.
pub type Go = Rc<dyn Fn(&str)>;

/// Answers one editor event for the page on screen.
pub fn handle(
    app: AppState,
    state: PageState,
    dictionary: Dictionary,
    go: &Go,
    event: EditorEvent,
) {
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
    }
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
