//! Sync: the status with Sync now and Disconnect, or linking a folder (desktop) or Dropbox.

pub mod dropbox;

use core::fmt::Write as _;

use leptos::prelude::{
    AddAnyAttr, ClassAttribute, ElementChild, Get, GetUntracked, IntoAny, IntoView, Memo, RwSignal,
    Set, With, component, view,
};
use leptos::task::spawn_local;
use wa_api::{ConnectFolder, DisconnectRemote, RemoteKind, SyncNow, SyncStatus};

use super::folder::FolderField;
use super::row::{Row, Section};
use crate::components::{Button, ButtonStyle, Dialog, SyncChip, last_synced};
use crate::platform;
use crate::state::use_app;

/// The sync section.
#[component]
pub fn SyncSection() -> impl IntoView {
    let app = use_app();
    let remote = Memo::new(move |_| {
        app.sync
            .with(|s| s.as_ref().map_or(RemoteKind::None, |s| s.remote))
    });
    let title = move || match remote.get() {
        RemoteKind::None => "Not syncing",
        RemoteKind::Folder => "A folder",
        RemoteKind::Dropbox => "Dropbox",
    };
    view! {
        <Section id="sync" title="Sync">
            <div class="wa-setting">
                <div class="wa-setting__text">
                    <span class="wa-setting__title">{title}</span>
                    <span class="wa-setting__detail">{move || app.sync.with(|s| describe(s.as_ref()))}</span>
                </div>
                <div class="wa-setting__control"><SyncChip /></div>
            </div>
            {move || match remote.get() {
                RemoteKind::None => view! {
                    {(!platform::is_android()).then(|| view! { <FolderLink /> })}
                    <dropbox::Dropbox />
                }.into_any(),
                RemoteKind::Folder | RemoteKind::Dropbox => view! { <Connected /> }.into_any(),
            }}
        </Section>
    }
}

/// One line about the sync status.
fn describe(status: Option<&SyncStatus>) -> String {
    let Some(status) = status.filter(|status| status.remote != RemoteKind::None) else {
        return "Your vault stays on this device. Link a folder or Dropbox to write on more than one.".to_owned();
    };
    let mut line = last_synced(Some(status)).unwrap_or_else(|| "Not synced yet".to_owned());
    if status.pending > 0 {
        let _written = write!(line, " · {} waiting", status.pending);
    }
    if status.conflicts > 0 {
        let _written = write!(line, " · {} conflict copies to review", status.conflicts);
    }
    line
}

/// Sync now, and Disconnect after a confirmation.
#[component]
fn Connected() -> impl IntoView {
    let app = use_app();
    let confirm = RwSignal::new(false);
    let busy = RwSignal::new(false);
    let sync_now = move |_| {
        busy.set(true);
        spawn_local(async move {
            match app.call(&SyncNow).await {
                Ok(status) => app.sync.set(Some(status)),
                Err(error) => app.toasts.error(&error),
            }
            busy.set(false);
        });
    };
    let disconnect = move |_| {
        confirm.set(false);
        spawn_local(async move {
            match app.call(&DisconnectRemote).await {
                Ok(status) => {
                    app.sync.set(Some(status));
                    app.toasts.show("Sync is off on this device.");
                },
                Err(error) => app.toasts.error(&error),
            }
        });
    };
    view! {
        <div class="wa-setting wa-setting--actions">
            <Button variant=ButtonStyle::Tonal icon="sync" on:click=sync_now attr:disabled=move || busy.get()>
                "Sync now"
            </Button>
            <Button variant=ButtonStyle::Text on:click=move |_| confirm.set(true)>"Disconnect"</Button>
        </div>
        <Dialog open=confirm headline="Stop syncing?" icon="cloud_off">
            <p class="wa-dialog__body">
                "This device stops syncing and forgets its access. Your files stay where they are."
            </p>
            <div class="wa-dialog__actions">
                <Button variant=ButtonStyle::Text on:click=move |_| confirm.set(false)>"Cancel"</Button>
                <Button variant=ButtonStyle::Text on:click=disconnect>"Disconnect"</Button>
            </div>
        </Dialog>
    }
}

/// "Use a folder…": a path in a dialog, then `sync.connect_folder`.
#[component]
fn FolderLink() -> impl IntoView {
    let app = use_app();
    let open = RwSignal::new(false);
    let path = RwSignal::new(String::new());
    let connect = move |_| {
        let chosen = path.get_untracked();
        if chosen.trim().is_empty() {
            return;
        }
        open.set(false);
        spawn_local(async move {
            match app.call(&ConnectFolder { path: chosen }).await {
                Ok(status) => app.sync.set(Some(status)),
                Err(error) => app.toasts.error(&error),
            }
        });
    };
    view! {
        <Row title="A folder" detail="Syncthing, a Dropbox folder or a USB stick: any folder kept in step.">
            <Button variant=ButtonStyle::Outlined icon="folder" on:click=move |_| open.set(true)>
                "Use a folder…"
            </Button>
        </Row>
        <Dialog open=open headline="Sync with a folder" icon="folder">
            <p class="wa-dialog__body">
                "Only encrypted files with random names go there. Pick an empty folder, or the one your other device uses."
            </p>
            <FolderField value=path picker_title="Choose the sync folder" />
            <div class="wa-dialog__actions">
                <Button variant=ButtonStyle::Text on:click=move |_| open.set(false)>"Cancel"</Button>
                <Button variant=ButtonStyle::Text on:click=connect>"Connect"</Button>
            </div>
        </Dialog>
    }
}
