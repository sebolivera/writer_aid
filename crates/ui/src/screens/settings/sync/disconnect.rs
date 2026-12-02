//! Disconnect, after a confirmation (shared with `screens/unlock`).

use leptos::prelude::{
    AddAnyAttr, ClassAttribute, ElementChild, IntoView, RwSignal, Set, component, view,
};
use leptos::task::spawn_local;
use wa_api::DisconnectRemote;

use crate::components::{Button, ButtonStyle, Dialog};
use crate::state::{use_app, use_linking};

/// What is being stopped, which decides the words.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Stopping {
    /// The sync of an open vault.
    #[default]
    Sync,
    /// A join whose vault has not arrived.
    Join,
}

impl Stopping {
    /// The button, the headline, the body and the toast.
    pub const fn words(self) -> [&'static str; 4] {
        match self {
            Self::Sync => [
                "Disconnect",
                "Stop syncing?",
                "This device stops syncing and forgets its access. Your files stay where they are.",
                "Sync is off on this device.",
            ],
            Self::Join => [
                "Stop joining",
                "Stop joining?",
                "This device forgets the place it was joining. No files are deleted: not the ones that arrived here, not the ones there. Your other devices are not affected, and you can join again later.",
                "Joining stopped. No files were deleted.",
            ],
        }
    }
}

/// Stops syncing on this device and forgets its access, once confirmed; files stay.
#[component]
pub fn DisconnectButton(
    /// What it stops.
    #[prop(optional)]
    stopping: Stopping,
) -> impl IntoView {
    let app = use_app();
    let linking = use_linking();
    let confirm = RwSignal::new(false);
    let [action, headline, body, done] = stopping.words();
    let disconnect = move |_| {
        confirm.set(false);
        spawn_local(async move {
            match app.call(&DisconnectRemote).await {
                Ok(status) => {
                    linking.forget();
                    app.sync.set(Some(status));
                    app.toasts.show(done);
                },
                Err(error) => app.toasts.error(&error),
            }
        });
    };
    view! {
        <Button variant=ButtonStyle::Text on:click=move |_| confirm.set(true)>{action}</Button>
        <Dialog open=confirm headline=headline icon="cloud_off">
            <p class="wa-dialog__body">{body}</p>
            <div class="wa-dialog__actions">
                <Button variant=ButtonStyle::Text on:click=move |_| confirm.set(false)>"Cancel"</Button>
                <Button variant=ButtonStyle::Text on:click=disconnect>{action}</Button>
            </div>
        </Dialog>
    }
}
