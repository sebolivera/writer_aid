//! Sync and conflicts: a status button on the desk, a panel (remote, phase, changes waiting,
//! last success, Sync now) with the conflict copies, and a desk card when copies wait.
//!
//! The panel opens as a dialog from the desk or `/?sync`; [`SyncScreen`] is it as a screen.

pub mod conflicts;

pub use self::conflicts::ConflictsCard;
pub mod unreadable;

use leptos::prelude::{
    AddAnyAttr, AriaAttributes, ClassAttribute, ElementChild, Get, GetUntracked, GlobalAttributes,
    IntoView, Memo, OnAttribute, RwSignal, Set, With, component, view,
};
use leptos::task::spawn_local;
use wa_api::{RemoteKind, SyncNow, SyncPhase, SyncStatus};

use self::conflicts::ConflictList;
use self::unreadable::Unreadable;
use super::super::PaneBody;
use super::super::marks::conflicts::MarkConflicts;
use super::super::search::kit::count;
use super::super::settings::sync::needs_link;
use super::super::settings::sync::paused::{PausedNotice, is_paused};
use crate::components::sync_chip::SyncLook;
use crate::components::{Button, ButtonStyle, Dialog, Icon, TopBar, last_synced};
use crate::platform;
use crate::state::attempt::sentence;
use crate::state::use_app;

/// The remote as the writer reads it.
pub const fn remote_name(remote: RemoteKind) -> &'static str {
    match remote {
        RemoteKind::None => "Not syncing",
        RemoteKind::Folder => "A sync folder",
        RemoteKind::Dropbox => "Dropbox",
    }
}

/// What sync is doing, in a calm sentence.
pub fn phase_line(status: &SyncStatus) -> String {
    match (&status.phase, status.pending) {
        (SyncPhase::Idle, 0) => "Up to date.".to_owned(),
        (SyncPhase::Idle, waiting) => format!(
            "{} waiting to go up.",
            count(
                usize::try_from(waiting).unwrap_or(usize::MAX),
                "change",
                "changes"
            )
        ),
        (SyncPhase::Syncing, _) => "Syncing now…".to_owned(),
        (SyncPhase::Offline, _) => "Offline. Changes wait safely on this device.".to_owned(),
        (SyncPhase::Error(_), _) if is_paused(status) => "Paused.".to_owned(),
        (SyncPhase::Error(why), _) => format!(
            "The last sync did not finish. {} Your words are safe on this device.",
            sentence(why)
        ),
    }
}

/// The sync status as a chip-like button that opens the panel.
#[component]
pub fn SyncButton(
    /// Whether the panel is open.
    open: RwSignal<bool>,
) -> impl IntoView {
    let app = use_app();
    let look = Memo::new(move |_| app.sync.with(|status| SyncLook::of(status.as_ref())));
    let tip = move || {
        app.sync
            .with(|status| last_synced(status.as_ref()))
            .unwrap_or_else(|| look.get().label)
    };
    view! {
        <button
            type="button"
            class=move || format!("wa-sync wa-sync--{} wa-desk__sync", look.get().variant)
            title=tip
            aria-haspopup="dialog"
            on:click=move |_| open.set(true)
        >
            <Icon name=move || look.get().icon />
            <span class="wa-sync__label">{move || look.get().label}</span>
        </button>
    }
}

/// The panel in a dialog; its content is built only while open.
#[component]
pub fn SyncDialog(
    /// Whether it shows.
    open: RwSignal<bool>,
) -> impl IntoView {
    view! {
        <Dialog open=open headline="Sync and conflicts" icon="sync">
            {move || open.get().then(|| view! { <SyncPanel on_open=open /> })}
            <div class="wa-dialog__actions">
                <Button variant=ButtonStyle::Text on:click=move |_| open.set(false)>"Close"</Button>
            </div>
        </Dialog>
    }
}

/// The panel as a screen, for a `/sync` route.
#[component]
pub fn SyncScreen() -> impl IntoView {
    view! {
        <TopBar title="Sync" back="/" />
        <PaneBody>
            <div class="wa-syncpanel-page">
                <SyncPanel />
            </div>
        </PaneBody>
    }
}

/// Status, Sync now, and the conflict copies. Opening a copy sets `on_open` to false (a
/// dialog closes itself with it).
#[component]
pub fn SyncPanel(
    /// Set to false when the writer opens a copy.
    #[prop(optional)]
    on_open: Option<RwSignal<bool>>,
) -> impl IntoView {
    let app = use_app();
    let busy = RwSignal::new(false);
    let remote = move || {
        app.sync
            .with(|status| status.as_ref().map_or(RemoteKind::None, |s| s.remote))
    };
    let sync_now = move |_| {
        if busy.get_untracked() {
            return;
        }
        busy.set(true);
        spawn_local(async move {
            match app.call(&SyncNow).await {
                Ok(status) => {
                    app.sync.set(Some(status));
                    app.refresh_titles();
                },
                Err(error) => app.toasts.error(&error),
            }
            busy.set(false);
        });
    };
    let relink = move || app.sync.with(|s| s.as_ref().is_some_and(needs_link));
    let detail = move || app.sync.with(|status| detail_line(status.as_ref()));
    let look = Memo::new(move |_| app.sync.with(|status| SyncLook::of(status.as_ref())));
    view! {
        <div class="wa-syncpanel">
            <div class=move || format!("wa-syncpanel__status wa-syncpanel__status--{}", look.get().variant)>
                <span class="wa-syncpanel__icon"><Icon name=move || look.get().icon /></span>
                <div class="wa-syncpanel__text">
                    <p class="wa-syncpanel__title">{move || remote_name(remote())}</p>
                    <p class="wa-syncpanel__detail">{detail}</p>
                </div>
            </div>
            <PausedNotice />
            <div class="wa-syncpanel__actions">
                {move || (remote() != RemoteKind::None).then(|| view! {
                    <Button variant=ButtonStyle::Tonal icon="sync" on:click=sync_now attr:disabled=move || busy.get()>
                        "Sync now"
                    </Button>
                })}
                <a class="wa-btn wa-btn--text" href="/settings#sync">
                    {move || if relink() { "Connect Dropbox again" } else { "Sync settings" }}
                </a>
            </div>
            <h3 class="wa-syncpanel__heading">"Conflict copies"</h3>
            <ConflictList on_open=on_open /> <MarkConflicts />
            <Unreadable />
        </div>
    }
}

/// The line under the remote's name: phase and last success, or why nothing syncs.
pub fn detail_line(status: Option<&SyncStatus>) -> String {
    match status.filter(|status| status.remote != RemoteKind::None) {
        Some(status) => {
            let when = last_synced(Some(status)).unwrap_or_else(|| "Not synced yet".to_owned());
            format!("{} {when}.", phase_line(status))
        },
        None => local_only(platform::is_android(), " in the settings"),
    }
}

/// Said while nothing syncs, with `place` after what to link; Android has no folder sync.
pub fn local_only(android: bool, place: &str) -> String {
    let what = if android {
        "Dropbox"
    } else {
        "a folder or Dropbox"
    };
    format!("Your vault stays on this device. Link {what}{place} to write on more than one.")
}

#[cfg(test)]
mod tests {
    use wa_api::{RemoteKind, SyncPhase, SyncStatus};

    use super::{local_only, phase_line};

    #[test]
    fn without_sync_android_offers_only_dropbox() {
        for place in ["", " in the settings"] {
            let android = local_only(true, place);
            assert!(
                android.contains("Link Dropbox") && !android.contains("folder"),
                "{android}"
            );
            let desktop = local_only(false, place);
            assert!(desktop.contains("a folder or Dropbox"), "{desktop}");
        }
    }

    fn status(phase: SyncPhase, pending: u32) -> SyncStatus {
        SyncStatus {
            remote: RemoteKind::Dropbox,
            phase,
            pending,
            conflicts: 0,
            last_success: None,
            problem: None,
            other_versions: false,
            failed_files: Vec::new(),
            app_key: None,
        }
    }

    #[test]
    fn phases_read_calmly() {
        let idle = phase_line(&status(SyncPhase::Idle, 0));
        assert_eq!(idle, "Up to date.", "idle");
        let pending = phase_line(&status(SyncPhase::Idle, 2));
        assert_eq!(pending, "2 changes waiting to go up.", "pending");
        let failed = phase_line(&status(SyncPhase::Error("the disk is full".to_owned()), 0));
        assert!(
            failed.contains("safe") && failed.contains("The disk is full."),
            "the reason: {failed}"
        );
    }
}
