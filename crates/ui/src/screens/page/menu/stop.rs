//! "Stop for today": saves everything, asks what happens next (`bridge.set`), and offers to
//! lock the vault.

use leptos::prelude::{
    AddAnyAttr, Callback, ClassAttribute, ElementChild, GetUntracked, IntoView, RwSignal, Set,
    component, view,
};
use leptos::task::spawn_local;
use wa_api::SetBridge;

use super::super::editor::EditorRef;
use super::super::session::PageState;
use super::super::{lastopen, saver};
use crate::components::{Button, ButtonStyle, Dialog, FieldKind, TextField};
use crate::state::use_app;

/// The "What happens next?" dialog.
#[component]
pub fn StopDialog(
    /// Shown while true.
    open: RwSignal<bool>,
    /// The page on screen (remembered with the note).
    state: PageState,
    /// Its editor, saved first.
    editor: EditorRef,
) -> impl IntoView {
    let app = use_app();
    let note = RwSignal::new(String::new());
    let stop = move |_| {
        let text = note.get_untracked().trim().to_owned();
        let page = state.id.get_untracked();
        open.set(false);
        state.flush(app, editor);
        lastopen::flush(app);
        spawn_local(async move {
            saver::settled().await;
            match app.call(&SetBridge { text, page }).await {
                Ok(()) => {
                    note.set(String::new());
                    let lock = Callback::new(move |()| app.lock_now());
                    app.toasts
                        .with_action("Saved for next time. Good work today.", "Lock", lock);
                },
                Err(error) => app.toasts.error(&error),
            }
        });
    };
    view! {
        <Dialog open=open headline="What happens next?" icon="dark_mode">
            <p class="wa-dialog__body">"A line for tomorrow. It waits on the desk when you come back."</p>
            <TextField label="Next time…" value=note kind=FieldKind::Multiline autofocus=true />
            <div class="wa-dialog__actions">
                <Button variant=ButtonStyle::Text on:click=move |_| open.set(false)>"Not now"</Button>
                <Button variant=ButtonStyle::Text on:click=stop>"Save and stop"</Button>
            </div>
        </Dialog>
    }
}
