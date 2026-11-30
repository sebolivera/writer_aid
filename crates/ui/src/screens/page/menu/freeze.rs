//! "Freeze draft": a snapshot of every manuscript page under one name, such as "Draft 2".

use leptos::prelude::{
    AddAnyAttr, ClassAttribute, Effect, ElementChild, Get, GetUntracked, IntoView, RwSignal, Set,
    component, view,
};
use leptos::task::spawn_local;
use wa_api::{FreezeDraft, ListSnapshots, SnapshotInfo};

use super::super::editor::EditorRef;
use super::super::session::PageState;
use super::super::{changes, saver};
use crate::components::{Button, ButtonStyle, Dialog, TextField};
use crate::state::use_app;

/// "Draft N", one past the highest "Draft N" among these snapshots.
pub fn next_draft(snapshots: &[SnapshotInfo]) -> String {
    let highest = snapshots
        .iter()
        .filter_map(|snapshot| {
            snapshot
                .label
                .strip_prefix("Draft ")?
                .trim()
                .parse::<u32>()
                .ok()
        })
        .max()
        .unwrap_or(0);
    format!("Draft {}", highest.saturating_add(1))
}

/// Asks for the draft's name, then freezes every manuscript page under it.
#[component]
pub fn FreezeDialog(
    /// Shown while true.
    open: RwSignal<bool>,
    /// The page on screen, whose snapshots suggest the name.
    state: PageState,
    /// Its editor, saved first.
    editor: EditorRef,
) -> impl IntoView {
    let app = use_app();
    let name = RwSignal::new("Draft 1".to_owned());
    Effect::new(move |_| {
        let (true, Some(id)) = (open.get(), state.id.get_untracked()) else {
            return;
        };
        spawn_local(async move {
            if let Ok(found) = app.call(&ListSnapshots { id }).await {
                name.set(next_draft(&found));
            }
        });
    });
    let freeze = move |_| {
        let label = name.get_untracked().trim().to_owned();
        if label.is_empty() {
            return;
        }
        open.set(false);
        state.flush(app, editor);
        spawn_local(async move {
            saver::settled().await;
            match app.call(&FreezeDraft { label }).await {
                Ok(count) => {
                    app.toasts.show(format!(
                        "Froze {count} pages. You can go back to them any time."
                    ));
                    changes::bump_snapshots();
                },
                Err(error) => app.toasts.error(&error),
            }
        });
    };
    view! {
        <Dialog open=open headline="Freeze this draft?" icon="bookmark">
            <p class="wa-dialog__body">
                "Every page of the manuscript gets a snapshot under this name, so you can always go back to it."
            </p>
            <TextField label="Name" value=name />
            <div class="wa-dialog__actions">
                <Button variant=ButtonStyle::Text on:click=move |_| open.set(false)>"Cancel"</Button>
                <Button variant=ButtonStyle::Text on:click=freeze>"Freeze"</Button>
            </div>
        </Dialog>
    }
}

#[cfg(test)]
mod tests {
    use wa_api::SnapshotInfo;
    use wa_domain::{SnapshotId, Timestamp};

    use super::next_draft;

    fn snapshot(label: &str) -> SnapshotInfo {
        SnapshotInfo {
            id: SnapshotId::from_bytes([1; 16]),
            label: label.to_owned(),
            taken: Timestamp::from_millis(0),
            words: 0,
        }
    }

    #[test]
    fn drafts_count_up() {
        assert_eq!(next_draft(&[]), "Draft 1", "first");
        let taken = [
            snapshot("Draft 1"),
            snapshot("Snapshot"),
            snapshot("Draft 3"),
        ];
        assert_eq!(next_draft(&taken), "Draft 4", "after the highest");
    }
}
