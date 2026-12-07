//! Sync stopped itself because the sync location looks empty or disconnected: a calm
//! notice that says what to check. It never offers a destructive way out.

use leptos::prelude::{
    ClassAttribute, CollectView, ElementChild, Get, GlobalAttributes, IntoView, Memo, With,
    component, view,
};
use wa_api::{RemoteKind, SyncProblem, SyncStatus};

use crate::components::Icon;
use crate::state::use_app;

/// Whether sync stopped before changing anything, because its location looks wrong.
pub fn is_paused(status: &SyncStatus) -> bool {
    status.remote != RemoteKind::None && status.problem == Some(SyncProblem::LocationMissing)
}

/// What to look at, for each kind of location.
pub const fn checks(remote: RemoteKind) -> &'static [&'static str] {
    match remote {
        RemoteKind::Dropbox => &[
            "On dropbox.com, look in Apps, then your app's folder: are its files there?",
            "If they are gone, look in Deleted files on dropbox.com. Dropbox can often restore them.",
            "Check that this device uses the same Dropbox account and app as your other devices.",
        ],
        RemoteKind::Folder => &[
            "Is the drive plugged in, and the folder where it was?",
            "Has your sync tool finished, and does it show the files?",
        ],
        RemoteKind::None => &[],
    }
}

/// The title and the calm explanation.
pub const fn words(joining: bool) -> (&'static str, &'static str) {
    if joining {
        (
            "Joining is paused",
            "The sync location looks empty or disconnected. Nothing was changed, here or there. Files that already arrived are kept.",
        )
    } else {
        (
            "Sync is paused to protect your writing",
            "The sync location looks empty or disconnected. Nothing was changed, here or there. You can keep writing: your words are safe on this device.",
        )
    }
}

/// The notice; nothing while sync is fine.
#[component]
pub fn PausedNotice(
    /// The vault has not arrived here yet.
    #[prop(optional)]
    joining: bool,
) -> impl IntoView {
    let (title, body) = words(joining);
    let app = use_app();
    let place = Memo::new(move |_| {
        app.sync
            .with(|s| s.as_ref().filter(|s| is_paused(s)).map(|s| s.remote))
    });
    view! {
        <div role="status">
            {move || place.get().map(|remote| view! {
                <div class="wa-paused">
                    <p class="wa-paused__title"><Icon name="sync_problem" />{title}</p>
                    <p>{body}</p>
                    <p>"What to check:"</p>
                    <ul class="wa-paused__checks">
                        {checks(remote).iter().map(|line| view! { <li>{*line}</li> }).collect_view()}
                    </ul>
                    <p>"Leave everything else as it is. When the files are back, sync again."</p>
                </div>
            })}
        </div>
    }
}

#[cfg(test)]
mod tests {
    use wa_api::{RemoteKind, SyncPhase, SyncProblem, SyncStatus};

    use super::{checks, is_paused, words};

    #[test]
    fn only_a_missing_location_pauses() {
        let mut status = SyncStatus {
            remote: RemoteKind::Folder,
            phase: SyncPhase::Error("any other wording".to_owned()),
            pending: 0,
            conflicts: 0,
            last_success: None,
            problem: Some(SyncProblem::LocationMissing),
            other_versions: false,
            failed_files: Vec::new(),
            app_key: None,
        };
        assert!(is_paused(&status), "whatever the wording");
        status.problem = None;
        let old = "the sync location looks empty or disconnected; nothing was changed";
        status.phase = SyncPhase::Error(old.to_owned());
        assert!(!is_paused(&status), "the wording alone means nothing");
    }

    #[test]
    fn it_says_nothing_changed() {
        for joining in [true, false] {
            assert!(
                words(joining).1.contains("Nothing was changed"),
                "{joining}"
            );
        }
        assert!(!words(true).1.contains("writing"), "no vault here yet");
    }

    #[test]
    fn no_check_suggests_a_way_to_lose_files() {
        for remote in [RemoteKind::Dropbox, RemoteKind::Folder] {
            for line in checks(remote) {
                let line = line.to_lowercase();
                for word in ["delete ", "remove", "create", "disconnect", "link "] {
                    assert!(!line.contains(word), "{word}: {line}");
                }
            }
        }
    }
}
