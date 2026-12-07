//! Joining the vault of another device: Dropbox, or a folder on desktop. Once connected,
//! [`super::finish`] takes over until the vault has arrived.

use leptos::ev::SubmitEvent;
use leptos::prelude::{
    AddAnyAttr, AriaAttributes, ClassAttribute, Effect, ElementChild, Get, IntoView, OnAttribute,
    RwSignal, Set, Show, component, view,
};

use super::flow::Flow;
use super::title::StepTitle;
use crate::components::{Button, ButtonStyle};
use crate::screens::settings::folder::FolderField;
use crate::screens::settings::sync::attempt::AttemptError;
use crate::screens::settings::sync::connect_folder;
use crate::screens::settings::sync::dropbox::DropboxLink;
use crate::screens::settings::sync::guide::FindKey;
use crate::state::attempt::Attempt;
use crate::state::{use_app, use_linking};
use crate::{backend, platform};

/// The join form.
#[component]
pub fn Join(
    /// The screen's state.
    flow: Flow,
) -> impl IntoView {
    let app = use_app();
    let linking = use_linking();
    if backend::preview().as_deref() == Some("empty") {
        Effect::new(move |_| {
            linking.code.set("preview".to_owned());
            linking.finish(app);
        });
    } else {
        linking.resume(app);
    }
    let at_key = move || !linking.entering.get();
    view! {
        <section class="wa-unlock__step" aria-labelledby="wa-join-title">
            <StepTitle flow=flow id="wa-join-title" title="Join my existing vault" />
            <Show when=at_key>
            <p class="wa-unlock__text">
                "Your other device must say Synced first. Then connect this one to the same place."
            </p>
            <h3 class="wa-unlock__subtitle">"With Dropbox"</h3>
            <p class="wa-unlock__text">{move || same_app(linking.uses_own())}</p>
            </Show>
            <DropboxLink main=true />
            <Show when=at_key>
                <Show when=move || linking.uses_own()><FindKey /></Show>
                {(!platform::is_android()).then(|| view! { <JoinFolder /> })}
            </Show>
        </section>
    }
}

/// What to sign in with: the same Dropbox account, and the same App key if `own`.
pub const fn same_app(own: bool) -> &'static str {
    if own {
        "Use the same App key as on your other device. Your browser opens Dropbox, which shows a code to paste here."
    } else {
        "Sign in to the same Dropbox account as your other device. Your browser opens Dropbox, which shows a code to paste here. Does your other device use its own Dropbox app? Choose Use my own Dropbox app."
    }
}

/// Joining through a folder that a sync tool keeps in step.
#[component]
pub fn JoinFolder() -> impl IntoView {
    let app = use_app();
    let path = RwSignal::new(String::new());
    let attempt = Attempt::default();
    let submit = move |event: SubmitEvent| {
        event.prevent_default();
        connect_folder(app, attempt, path, || ());
    };
    view! {
        <form class="wa-unlock__step" on:submit=submit aria-labelledby="wa-join-folder">
            <h3 class="wa-unlock__subtitle" id="wa-join-folder">"With a folder"</h3>
            <p class="wa-unlock__text">"The same synced folder your other device uses."</p>
            <FolderField value=path picker_title="Choose the sync folder" attempt=attempt />
            <AttemptError attempt=attempt id="wa-folder-error" />
            <Button submit=true variant=ButtonStyle::Outlined icon="folder" attr:disabled=move || attempt.busy.get()>
                {move || if attempt.busy.get() { "Connecting…" } else { "Join from folder" }}
            </Button>
        </form>
    }
}
