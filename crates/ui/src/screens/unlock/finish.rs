//! A join under way or cut short: progress, the way on, recover, stop.

use leptos::prelude::{
    AddAnyAttr, AriaAttributes, ClassAttribute, ElementChild, Get, GlobalAttributes, IntoAny,
    IntoView, Memo, Set, Show, Signal, With, component, view,
};
use wa_api::{RemoteKind, SyncNow, SyncPhase, SyncStatus};

use super::flow::{Flow, Step};
use super::join::JoinFolder;
use crate::components::{Button, ButtonStyle};
use crate::platform;
use crate::screens::settings::sync::attempt::AttemptError;
use crate::screens::settings::sync::disconnect::{DisconnectButton, Stopping};
use crate::screens::settings::sync::dropbox::DropboxLink;
use crate::screens::settings::sync::guide::FindKey;
use crate::screens::settings::sync::paused::{PausedNotice, is_paused};
use crate::state::attempt::{Attempt, connected, sentence};
use crate::state::{use_app, use_linking};

/// The app's fixed reason when Dropbox has no access any more.
const NO_ACCESS: &str = "needs to be connected again";

/// What can finish the join.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Way {
    /// Waiting: files are arriving.
    Wait,
    /// Trying again.
    Retry,
    /// Signing in to Dropbox again: without access, trying again cannot work.
    Relink,
    /// Trying again once the sync location is back.
    Restore,
}

/// What can finish a join with this status.
pub fn way(status: &SyncStatus) -> Way {
    match &status.phase {
        SyncPhase::Syncing => Way::Wait,
        SyncPhase::Error(_) if is_paused(status) => Way::Restore,
        SyncPhase::Error(why)
            if status.remote == RemoteKind::Dropbox && why.contains(NO_ACCESS) =>
        {
            Way::Relink
        },
        SyncPhase::Error(_) | SyncPhase::Offline | SyncPhase::Idle => Way::Retry,
    }
}

/// What stands between this device and the vault.
pub fn progress(phase: &SyncPhase) -> String {
    match phase {
        SyncPhase::Syncing => {
            "Bringing your encrypted files to this device. Keep the app open.".to_owned()
        },
        SyncPhase::Offline => {
            "The connection dropped. Try again once you are back online.".to_owned()
        },
        SyncPhase::Error(why) => sentence(why),
        SyncPhase::Idle => "Not everything has arrived yet. Try again.".to_owned(),
    }
}

/// The unfinished join. Files that already arrived are kept whatever the writer picks.
#[component]
pub fn FinishJoin(
    /// The screen's state.
    flow: Flow,
) -> impl IntoView {
    let app = use_app();
    let linking = use_linking();
    linking.resume(app);
    let attempt = Attempt::default();
    let path = Memo::new(move |_| app.sync.with(|s| s.as_ref().map_or(Way::Retry, way)));
    let relink = Memo::new(move |_| path.get() == Way::Relink || linking.entering.get());
    let paused = Memo::new(move |_| path.get() == Way::Restore);
    let line = move || app.sync.with(|s| s.as_ref().map(|s| progress(&s.phase)));
    let title = move || match path.get() {
        Way::Wait => "Joining your vault…",
        Way::Retry | Way::Relink | Way::Restore => "Finish joining",
    };
    let retry = move |style: ButtonStyle| {
        let busy = move || path.get() == Way::Wait || attempt.busy.get();
        let again = move |_| {
            attempt.run(app, &SyncNow, move |status| {
                if let Ok(status) = status {
                    connected(app, status);
                }
            });
        };
        view! {
            <Button variant=style icon="sync" on:click=again attr:disabled=busy>
                {move || if busy() { "Joining…" } else { "Try again" }}
            </Button>
        }
    };
    view! {
        <section class="wa-unlock__step" aria-labelledby="wa-finish-title">
            <h2 class="wa-unlock__title" id="wa-finish-title" tabindex="-1">{title}</h2>
            <Show when=move || !paused.get() fallback=|| view! { <PausedNotice joining=true /> }>
                <p class="wa-unlock__text" role="status">
                    {line}
                    {move || (path.get() != Way::Wait).then_some(" Files that already arrived are kept.")}
                </p>
            </Show>
            <Show when=move || !relink.get()>
                <div class="wa-unlock__actions">{retry(ButtonStyle::Filled)}</div>
            </Show>
            <AttemptError attempt=attempt />
            <Show when=move || !paused.get()><LinkAgain main=relink /></Show>
            <div class="wa-unlock__actions wa-unlock__actions--row">
                <Show when=move || relink.get()>{retry(ButtonStyle::Text)}</Show>
                <Button variant=ButtonStyle::Text on:click=move |_| flow.step.set(Step::Recover)>
                    "Recover with 24 words"
                </Button>
                <DisconnectButton stopping=Stopping::Join />
            </div>
        </section>
    }
}

/// Connecting to the same place again, for a lost sign-in or a moved folder.
#[component]
fn LinkAgain(#[prop(into)] main: Signal<bool>) -> impl IntoView {
    let app = use_app();
    let linking = use_linking();
    let remote = Memo::new(move |_| app.sync.with(|s| s.as_ref().map(|s| s.remote)));
    move || match remote.get() {
        Some(RemoteKind::Dropbox) => view! {
            <h3 class="wa-unlock__subtitle">"Link Dropbox again"</h3>
            <p class="wa-unlock__text">
                {move || if linking.uses_own() {
                    "Needed if the app was closed during the join. Use the same App key."
                } else {
                    "Needed if the app was closed during the join. Use the same Dropbox account."
                }}
            </p>
            <DropboxLink main=main />
            <Show when=move || !linking.entering.get() && linking.uses_own()><FindKey /></Show>
        }
        .into_any(),
        Some(RemoteKind::Folder) if !platform::is_android() => view! { <JoinFolder /> }.into_any(),
        Some(RemoteKind::Folder | RemoteKind::None) | None => ().into_any(),
    }
}

#[cfg(test)]
mod tests {
    use wa_api::{RemoteKind, SyncPhase, SyncProblem, SyncStatus};

    use super::{Way, progress, way};

    fn failed(why: &str) -> SyncPhase {
        SyncPhase::Error(why.to_owned())
    }

    #[test]
    fn every_phase_says_what_to_do() {
        let lost = failed("Dropbox needs to be connected again");
        assert_eq!(
            progress(&lost),
            "Dropbox needs to be connected again.",
            "why"
        );
        assert!(progress(&SyncPhase::Offline).contains("Try again"), "retry");
        assert!(progress(&SyncPhase::Syncing).contains("Keep"), "wait");
    }

    #[test]
    fn the_main_action_is_the_one_that_can_work() {
        let with = |remote, phase, problem| {
            way(&SyncStatus {
                remote,
                phase,
                pending: 0,
                conflicts: 0,
                last_success: None,
                problem,
                other_versions: false,
                failed_files: Vec::new(),
                app_key: None,
            })
        };
        let on = |remote, phase| with(remote, phase, None);
        let dropbox = |phase| on(RemoteKind::Dropbox, phase);
        assert_eq!(dropbox(SyncPhase::Syncing), Way::Wait, "arriving");
        assert_eq!(dropbox(SyncPhase::Offline), Way::Retry, "offline");
        let lost = failed("Dropbox needs to be connected again");
        assert_eq!(dropbox(lost.clone()), Way::Relink, "no access");
        assert_eq!(on(RemoteKind::Folder, lost), Way::Retry, "no sign-in");
        let missing = Some(SyncProblem::LocationMissing);
        let gone = with(RemoteKind::Dropbox, failed("any wording"), missing);
        assert_eq!(gone, Way::Restore, "gone");
    }
}
