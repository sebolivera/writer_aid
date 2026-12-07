//! Sync: the status with Sync now and Disconnect (and linking Dropbox again when it fails),
//! or linking a folder (desktop) or Dropbox.

pub mod attempt;
pub mod disconnect;
pub mod dropbox;
pub mod guide;
pub mod paused;

use core::fmt::Write as _;

use leptos::prelude::{
    AddAnyAttr, ClassAttribute, ElementChild, Get, GetUntracked, IntoAny, IntoView, Memo, RwSignal,
    Set, With, component, view,
};
use leptos::task::spawn_local;
use wa_api::{ConnectFolder, RemoteKind, SyncNow, SyncPhase, SyncStatus};

use self::attempt::AttemptError;
use self::disconnect::DisconnectButton;
use self::dropbox::DropboxLink;
use self::paused::{PausedNotice, is_paused};

use super::super::desk::sync::local_only;
use super::folder::FolderField;
use super::row::{Row, Section};
use crate::components::{Button, ButtonStyle, Dialog, SyncChip, last_synced};
use crate::platform;
use crate::state::attempt::{Attempt, connected, sentence};
use crate::state::{AppState, use_app, use_linking};

/// The sync section.
#[component]
pub fn SyncSection() -> impl IntoView {
    let app = use_app();
    use_linking().resume(app);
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
                    <span class="wa-setting__detail">{move || app.sync.with(|s| describe(s.as_ref(), platform::is_android()))}</span>
                </div>
                <div class="wa-setting__control"><SyncChip /></div>
            </div>
            {move || match remote.get() {
                RemoteKind::None => view! {
                    {(!platform::is_android()).then(|| view! { <FolderLink /> })}
                    <dropbox::Dropbox />
                }.into_any(),
                RemoteKind::Folder | RemoteKind::Dropbox => view! {
                    <PausedNotice />
                    <Reconnect />
                    <Connected />
                }.into_any(),
            }}
        </Section>
    }
}

/// One line about the sync status.
fn describe(status: Option<&SyncStatus>, android: bool) -> String {
    let Some(status) = status.filter(|status| status.remote != RemoteKind::None) else {
        return local_only(android, "");
    };
    let mut line = last_synced(Some(status)).unwrap_or_else(|| "Not synced yet".to_owned());
    if status.pending > 0 {
        let _written = write!(line, " · {} waiting", status.pending);
    }
    if let SyncPhase::Error(why) = &status.phase
        && !is_paused(status)
    {
        let _written = write!(line, " · {}", sentence(why));
    }
    if status.conflicts > 0 {
        let _written = write!(line, " · {} conflict copies to review", status.conflicts);
    }
    line
}

/// Whether Dropbox may need a new sign-in: it failed, or this device has no access yet. Not
/// while sync is paused: linking again is no way out of that.
pub fn needs_link(status: &SyncStatus) -> bool {
    status.remote == RemoteKind::Dropbox
        && matches!(status.phase, SyncPhase::Error(_))
        && !is_paused(status)
}

/// Linking Dropbox again, from a failed sync until one works, and while a sign-in waits for
/// its code (neither a retry nor a lock may take away a half-typed code).
#[component]
fn Reconnect() -> impl IntoView {
    let app = use_app();
    let linking = use_linking();
    let failed = Memo::new(move |before: Option<&bool>| {
        app.sync.with(|status| match status {
            Some(status) if needs_link(status) => true,
            Some(status) if status.phase == SyncPhase::Idle || is_paused(status) => false,
            Some(_) | None => before.copied().unwrap_or(false),
        })
    });
    let needed = Memo::new(move |_| failed.get() || linking.is_waiting());
    move || {
        needed.get().then(|| view! {
            <Row
                title="Connect Dropbox again"
                detail="Sync cannot use Dropbox now. If Sync now keeps failing, link it again with the same Dropbox account as your other devices. Your pages stay here."
                stack=true
            >
                <DropboxLink />
            </Row>
        })
    }
}

/// Sync now, and Disconnect after a confirmation.
#[component]
fn Connected() -> impl IntoView {
    let app = use_app();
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
    view! {
        <div class="wa-setting wa-setting--actions">
            <Button variant=ButtonStyle::Tonal icon="sync" on:click=sync_now attr:disabled=move || busy.get()>
                "Sync now"
            </Button>
            <DisconnectButton />
        </div>
    }
}

/// "Use a folder…": a path in a dialog, then `sync.connect_folder`.
#[component]
fn FolderLink() -> impl IntoView {
    let app = use_app();
    let open = RwSignal::new(false);
    let path = RwSignal::new(String::new());
    let attempt = Attempt::default();
    let connect = move |_| connect_folder(app, attempt, path, move || open.set(false));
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
            <FolderField value=path picker_title="Choose the sync folder" attempt=attempt />
            <AttemptError attempt=attempt id="wa-folder-error" />
            <div class="wa-dialog__actions">
                <Button variant=ButtonStyle::Text on:click=move |_| open.set(false)>"Cancel"</Button>
                <Button variant=ButtonStyle::Text on:click=connect attr:disabled=move || attempt.busy.get()>
                    "Connect"
                </Button>
            </div>
        </Dialog>
    }
}

/// Makes the folder at `path` the remote; `done` runs once it is.
pub fn connect_folder(
    app: AppState,
    attempt: Attempt,
    path: RwSignal<String>,
    done: impl FnOnce() + 'static,
) {
    let path = path.get_untracked().trim().to_owned();
    if path.is_empty() {
        return;
    }
    attempt.run(app, &ConnectFolder { path }, move |status| {
        if let Ok(status) = status {
            done();
            connected(app, status);
        }
    });
}

#[cfg(test)]
mod tests {
    use wa_api::{RemoteKind, SyncPhase, SyncProblem, SyncStatus};

    use super::{describe, needs_link};

    #[test]
    fn a_dropbox_without_access_says_so_and_can_be_linked_again() {
        let mut status = SyncStatus {
            remote: RemoteKind::Dropbox,
            phase: SyncPhase::Error("Dropbox needs to be connected again".to_owned()),
            pending: 0,
            conflicts: 0,
            last_success: None,
            problem: None,
            other_versions: false,
            failed_files: Vec::new(),
            app_key: None,
        };
        assert!(needs_link(&status), "Dropbox failed");
        let paused = SyncStatus {
            problem: Some(SyncProblem::LocationMissing),
            ..status.clone()
        };
        assert!(!needs_link(&paused), "linking again would not help");
        let line = describe(Some(&status), false);
        assert!(line.contains("needs to be connected again."), "{line}");
        status.phase = SyncPhase::Offline;
        assert!(!needs_link(&status), "offline passes by itself");
        status.phase = SyncPhase::Error("full".to_owned());
        status.remote = RemoteKind::Folder;
        assert!(!needs_link(&status), "a folder has no sign-in");
    }
}
