//! A folder path field, with the native picker when the app offers one.

use leptos::prelude::{
    AddAnyAttr, ClassAttribute, ElementChild, Get, IntoView, RwSignal, Set, Signal, component, view,
};
use leptos::task::spawn_local;

use crate::backend;
use crate::components::{Button, ButtonStyle, FieldKind, TextField};
use crate::state::attempt::Attempt;

/// A folder path (full, or starting with `~/`), typed or chosen with "Choose…" (desktop).
#[component]
pub fn FolderField(
    /// The path.
    value: RwSignal<String>,
    /// Title of the native picker window.
    picker_title: &'static str,
    /// The connection it is for; its error is shown as `wa-folder-error`.
    #[prop(optional)]
    attempt: Option<Attempt>,
) -> impl IntoView {
    let error = Signal::derive(move || attempt.and_then(|attempt| attempt.error.get()).is_some());
    let pick = move |_| {
        spawn_local(async move {
            if let Some(path) = backend::pick_folder(picker_title).await {
                value.set(path);
            }
        });
    };
    view! {
        <div class="wa-folder">
            <TextField
                label="Folder"
                value=value
                kind=FieldKind::Exact
                icon="folder"
                autocomplete="off"
                error=error
                described_by=Signal::derive(move || error.get().then(|| "wa-folder-error".to_owned()))
            />
            {backend::has_folder_picker().then(|| view! {
                <Button variant=ButtonStyle::Outlined on:click=pick>"Choose…"</Button>
            })}
        </div>
    }
}
