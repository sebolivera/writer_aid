//! Snapshots of the page: take one, see them newest first, restore one after a confirm.
//! A restore saves the open text first, and the backend keeps the replaced version too.

use leptos::prelude::{
    AddAnyAttr, ClassAttribute, CollectView, Effect, ElementChild, Get, GetUntracked, IntoView,
    RwSignal, Set, Show, With, component, view,
};
use leptos::task::spawn_local;
use wa_api::{ListSnapshots, RestoreSnapshot, SnapshotInfo, TakeSnapshot};
use wa_domain::{PageId, SnapshotId};

use super::super::editor::EditorRef;
use super::super::session::PageState;
use super::super::text::words;
use super::super::{changes, saver};
use crate::clock;
use crate::components::{Button, ButtonStyle, Dialog, IconButton};
use crate::state::{AppState, use_app};

/// How many snapshots show before "Show all".
const FEW: usize = 5;

/// Takes a snapshot of the page on screen now (after saving it).
pub fn take(app: AppState, state: PageState, editor: EditorRef) {
    let Some(id) = state.id.get_untracked() else {
        return;
    };
    state.flush(app, editor);
    spawn_local(async move {
        saver::settled().await;
        let call = TakeSnapshot {
            id,
            label: "Snapshot".to_owned(),
        };
        match app.call(&call).await {
            Ok(_snapshot) => {
                app.toasts.show("Snapshot taken");
                changes::bump_snapshots();
            },
            Err(error) => app.toasts.error(&error),
        }
    });
}

/// The snapshots section.
#[component]
pub fn Snapshots(
    /// The page on screen.
    state: PageState,
    /// Its editor, saved before a snapshot or a restore.
    editor: EditorRef,
) -> impl IntoView {
    let app = use_app();
    let list = RwSignal::new(Vec::<SnapshotInfo>::new());
    let all = RwSignal::new(false);
    let asked = RwSignal::new(None::<SnapshotInfo>);
    let confirm = RwSignal::new(false);
    Effect::new(move |_| {
        changes::track_snapshots();
        load(app, state.id.get(), list);
    });
    view! {
        <section class="wa-details__section">
            <div class="wa-details__head">
                <h3 class="wa-details__title">"Snapshots"</h3>
                <Button variant=ButtonStyle::Text icon="history" on:click=move |_| take(app, state, editor)>
                    "Take one"
                </Button>
            </div>
            <Show
                when=move || list.with(|list| !list.is_empty())
                fallback=|| view! { <p class="wa-details__empty">"None yet. Take one before a big change."</p> }
            >
                <div class="wa-list">{move || rows(list, all.get(), asked, confirm)}</div>
            </Show>
            <Show when=move || !all.get() && list.with(|list| list.len() > FEW)>
                <Button variant=ButtonStyle::Text on:click=move |_| all.set(true)>
                    {move || format!("Show all {}", list.with(Vec::len))}
                </Button>
            </Show>
            <Dialog open=confirm headline="Restore this snapshot?" icon="restore_from_trash">
                <p class="wa-dialog__body">
                    "It replaces the text, title and sheet of this page. The current version is kept as a snapshot first."
                </p>
                <div class="wa-dialog__actions">
                    <Button variant=ButtonStyle::Text on:click=move |_| confirm.set(false)>"Cancel"</Button>
                    <Button
                        variant=ButtonStyle::Text
                        on:click=move |_| {
                            confirm.set(false);
                            if let Some(snapshot) = asked.get_untracked() {
                                put_back(app, state, editor, snapshot.id);
                            }
                        }
                    >
                        "Restore"
                    </Button>
                </div>
            </Dialog>
        </section>
    }
}

/// One row per snapshot (the first few unless `all`), each with a restore button.
fn rows(
    list: RwSignal<Vec<SnapshotInfo>>,
    all: bool,
    asked: RwSignal<Option<SnapshotInfo>>,
    confirm: RwSignal<bool>,
) -> impl IntoView {
    let shown = if all { usize::MAX } else { FEW };
    list.get()
        .into_iter()
        .take(shown)
        .map(|snapshot| {
            let when = clock::ago(clock::now(), snapshot.taken);
            let detail = format!("{when} · {}", words(snapshot.words));
            let label = snapshot.label.clone();
            view! {
                <div class="wa-list-item wa-details__snapshot">
                    <span class="wa-list-item__text">
                        <span class="wa-list-item__headline">{label}</span>
                        <span class="wa-list-item__supporting">{detail}</span>
                    </span>
                    <IconButton
                        icon="restore_from_trash"
                        label="Restore this snapshot"
                        on:click=move |_| {
                            asked.set(Some(snapshot.clone()));
                            confirm.set(true);
                        }
                    />
                </div>
            }
        })
        .collect_view()
}

fn load(app: AppState, id: Option<PageId>, list: RwSignal<Vec<SnapshotInfo>>) {
    let Some(id) = id else {
        list.set(Vec::new());
        return;
    };
    spawn_local(async move {
        if let Ok(found) = app.call(&ListSnapshots { id }).await {
            list.set(found);
        }
    });
}

/// Saves the open text, restores `snapshot`, and reloads the page.
fn put_back(app: AppState, state: PageState, editor: EditorRef, snapshot: SnapshotId) {
    let Some(id) = state.id.get_untracked() else {
        return;
    };
    state.flush(app, editor);
    spawn_local(async move {
        saver::settled().await;
        if saver::unsaved(id) {
            app.toasts
                .show("Not restored: this page has changes that could not be saved yet.");
            return;
        }
        match app.call(&RestoreSnapshot { snapshot }).await {
            Ok(()) => {
                state.open(app, editor, id, None);
                app.toasts
                    .show("Restored. The version before is kept as a snapshot.");
                app.refresh_titles();
                changes::bump();
                changes::bump_snapshots();
            },
            Err(error) => app.toasts.error(&error),
        }
    });
}
