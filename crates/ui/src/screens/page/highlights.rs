//! Reading marks on the editor's text (ADR 0019): loaded when a page or a newer version of
//! it is shown, then carried along by the editor as the writer types.

use leptos::prelude::{Effect, Get, GetUntracked, RwSignal, With};
use leptos::task::spawn_local;
use wa_api::PageMarks;

use super::editor::EditorRef;
use super::saver;
use super::session::PageState;
use crate::state::AppState;

/// Loads the marks each time the page on screen or its version changes, once the editor is
/// `ready`.
pub fn follow(app: AppState, state: PageState, editor: EditorRef, ready: RwSignal<bool>) {
    Effect::new(move |_| {
        let shown = state
            .view
            .with(|view| view.as_ref().map(|view| view.page.id));
        if ready.get() && shown.is_some() {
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
