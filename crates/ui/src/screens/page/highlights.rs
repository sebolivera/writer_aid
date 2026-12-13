//! Reading marks on the editor's text (ADR 0019).
//!
//! Loaded when a page or a newer version of it is shown, after each sync round and when the
//! writer turns them on, then carried along by the editor as the writer types.

use leptos::prelude::{Effect, Get, GetUntracked, Memo, RwSignal, Track, With};
use leptos::task::spawn_local;
use wa_api::{MarksInEditor, PageMarks};

use super::editor::EditorRef;
use super::saver;
use super::session::PageState;
use crate::state::AppState;

/// Loads the marks once the editor is `ready`, whenever they may have changed.
///
/// That is: the page on screen or its version changes, a sync round ends (marks made on
/// another device change no page) or the writer turns them on. While hidden nothing loads.
pub fn follow(app: AppState, state: PageState, editor: EditorRef, ready: RwSignal<bool>) {
    let wanted = Memo::new(move |_| {
        app.settings
            .with(|settings| settings.editor.marks == MarksInEditor::Shown)
    });
    let synced = Memo::new(move |_| app.sync.with(|sync| sync.as_ref()?.last_success));
    Effect::new(move |_| {
        let shown = state
            .view
            .with(|view| view.as_ref().map(|view| view.page.id));
        synced.track();
        if ready.get() && shown.is_some() && wanted.get() {
            load(app, state, editor);
        }
    });
}

/// Asks for the page's marks once its text is saved. Their offsets are in the stored text,
/// so they are shown only if the editor still holds exactly that text; otherwise the marks
/// already shown stay, moved along with the edits.
fn load(app: AppState, state: PageState, editor: EditorRef) {
    spawn_local(async move {
        saver::settled().await;
        let Some(Some(id)) = state.id.try_get_untracked() else {
            return;
        };
        let before = editor.text();
        let spans = app.call(&PageMarks { id }).await.unwrap_or_default();
        let same_page = state.id.try_get_untracked() == Some(Some(id));
        let text = editor.text();
        let stored = saver::text(id);
        let fits = same_page && text == before && text == stored && !saver::unsaved(id);
        if let (true, Ok(json)) = (fits, serde_json::to_string(&spans)) {
            editor.marks(&json);
        }
    });
}
