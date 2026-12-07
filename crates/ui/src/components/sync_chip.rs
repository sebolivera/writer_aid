//! The sync status chip: synced, syncing, waiting, offline, or a problem.

use leptos::prelude::{
    ClassAttribute, ElementChild, Get, GlobalAttributes, IntoView, Memo, With, component, view,
};
use wa_api::{RemoteKind, SyncPhase, SyncStatus};

use super::Icon;
use crate::clock;
use crate::state::use_app;

/// How the chip looks for one status.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SyncLook {
    /// Class modifier: `synced`, `syncing`, `pending`, `offline` or `problem`.
    pub variant: &'static str,
    /// Icon name.
    pub icon: &'static str,
    /// The words on the chip.
    pub label: String,
}

impl SyncLook {
    /// The look for a status; `None` means sync is not set up.
    pub fn of(status: Option<&SyncStatus>) -> Self {
        let look = |variant, icon, label: &str| Self {
            variant,
            icon,
            label: label.to_owned(),
        };
        let Some(status) = status.filter(|status| status.remote != RemoteKind::None) else {
            return look("offline", "cloud_off", "Not syncing");
        };
        match (&status.phase, status.conflicts, status.pending) {
            (SyncPhase::Error(_), _, _) => look("problem", "sync_problem", "Sync problem"),
            (_, 1, _) => look("problem", "sync_problem", "1 conflict"),
            (_, conflicts @ 2.., _) => {
                look("problem", "sync_problem", &format!("{conflicts} conflicts"))
            },
            (SyncPhase::Syncing, _, _) => look("syncing", "sync", "Syncing"),
            (SyncPhase::Offline, _, _) => look("offline", "cloud_off", "Offline"),
            (SyncPhase::Idle, _, 0) => look("synced", "cloud_done", "Synced"),
            (SyncPhase::Idle, _, 1) => look("pending", "sync", "1 change waiting"),
            (SyncPhase::Idle, _, pending) => {
                look("pending", "sync", &format!("{pending} changes waiting"))
            },
        }
    }
}

/// When the last sync finished, as a phrase: "Synced 2 minutes ago".
pub fn last_synced(status: Option<&SyncStatus>) -> Option<String> {
    let then = status?.last_success?;
    Some(format!("Synced {}", clock::ago(clock::now(), then)))
}

/// The chip, linking to the sync screen. `compact` shows only the icon (for the rail).
#[component]
pub fn SyncChip(
    /// Icon only, with the words for screen readers and as a tooltip.
    #[prop(optional)]
    compact: bool,
) -> impl IntoView {
    let app = use_app();
    let look = Memo::new(move |_| app.sync.with(|status| SyncLook::of(status.as_ref())));
    let tip = move || {
        app.sync
            .with(|status| last_synced(status.as_ref()))
            .unwrap_or_else(|| look.get().label)
    };
    let class = move || {
        let size = if compact { " wa-sync--compact" } else { "" };
        format!("wa-sync wa-sync--{}{size}", look.get().variant)
    };
    view! {
        <a class=class href="/sync" title=tip>
            <Icon name=move || look.get().icon />
            <span class="wa-sync__label">{move || look.get().label}</span>
        </a>
    }
}

#[cfg(test)]
mod tests {
    use wa_api::{RemoteKind, SyncPhase, SyncStatus};

    use super::SyncLook;

    fn status(phase: SyncPhase, pending: u32, conflicts: u32) -> SyncStatus {
        SyncStatus {
            remote: RemoteKind::Dropbox,
            phase,
            pending,
            conflicts,
            last_success: None,
            problem: None,
            other_versions: false,
            failed_files: Vec::new(),
            app_key: None,
        }
    }

    #[test]
    fn looks_follow_the_status() {
        let label = |status: &SyncStatus| SyncLook::of(Some(status)).label;
        assert_eq!(SyncLook::of(None).label, "Not syncing", "no remote");
        assert_eq!(label(&status(SyncPhase::Idle, 0, 0)), "Synced", "idle");
        assert_eq!(
            label(&status(SyncPhase::Idle, 3, 0)),
            "3 changes waiting",
            "pending"
        );
        assert_eq!(
            label(&status(SyncPhase::Syncing, 3, 0)),
            "Syncing",
            "running"
        );
        assert_eq!(
            label(&status(SyncPhase::Offline, 0, 0)),
            "Offline",
            "offline"
        );
        assert_eq!(
            label(&status(SyncPhase::Idle, 0, 2)),
            "2 conflicts",
            "conflicts first"
        );
        let failed = status(SyncPhase::Error("timeout".to_owned()), 0, 1);
        assert_eq!(SyncLook::of(Some(&failed)).variant, "problem", "error");
    }
}
