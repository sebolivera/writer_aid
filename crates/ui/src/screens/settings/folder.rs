//! A folder path field, with the native picker when the app offers one.

use leptos::prelude::{
    AddAnyAttr, ClassAttribute, ElementChild, IntoView, RwSignal, Set, component, view,
};
use leptos::task::spawn_local;

use crate::backend;
use crate::components::{Button, ButtonStyle, TextField};

/// An absolute folder path, typed or chosen with "Choose…".
#[component]
pub fn FolderField(
    /// The path.
    value: RwSignal<String>,
    /// Title of the native picker window.
    picker_title: &'static str,
) -> impl IntoView {
    let pick = move |_| {
        spawn_local(async move {
            if let Some(path) = backend::pick_folder(picker_title).await {
                value.set(path);
            }
        });
    };
    view! {
        <div class="wa-folder">
            <TextField label="Folder" value=value icon="folder" autocomplete="off" />
            {backend::has_folder_picker().then(|| view! {
                <Button variant=ButtonStyle::Outlined on:click=pick>"Choose…"</Button>
            })}
        </div>
    }
}
