//! What the binder's pane and outline share: the tree, reloaded whenever pages change, and
//! the folded rows, kept for the whole session.

use core::time::Duration;
use std::collections::BTreeSet;

use leptos::prelude::{
    ArcRwSignal, Effect, Get, RwSignal, Set, SetValue, StoredValue, TimeoutHandle, Track, Update,
    UpdateValue, With, set_timeout_with_handle,
};
use leptos::task::spawn_local;
use wa_api::{ApiError, Binder};
use wa_domain::PageId;

use super::tree::{Outline, outline};
use crate::screens::page::changes;
use crate::state::AppState;

/// How long the binder waits after a change before it reloads (changes come in bursts).
const SETTLE: Duration = Duration::from_millis(400);

thread_local! {
    static FOLDED: ArcRwSignal<BTreeSet<PageId>> = ArcRwSignal::new(BTreeSet::new());
}

/// Whether the row of `id` is folded (tracked).
pub fn is_folded(id: PageId) -> bool {
    FOLDED.with(|folded| folded.with(|folded| folded.contains(&id)))
}

/// Folds or unfolds the row of `id`.
pub fn toggle(id: PageId) {
    FOLDED.with(|folded| {
        folded.update(|folded| {
            if !folded.remove(&id) {
                folded.insert(id);
            }
        });
    });
}

/// The folded rows (tracked).
pub fn folded() -> BTreeSet<PageId> {
    FOLDED.with(Get::get)
}

/// The binder as rows: loaded now, and again shortly after pages, titles or sync change.
/// `None` until the first answer.
pub fn use_outline(app: AppState) -> RwSignal<Option<Outline>> {
    let rows = RwSignal::new(None);
    let timer = StoredValue::new(None::<TimeoutHandle>);
    let load = move || {
        spawn_local(async move {
            match app.call(&Binder).await {
                Ok(tree) => rows.set(Some(outline(&tree))),
                Err(ApiError::Locked) => {},
                Err(error) => app.toasts.error(&error),
            }
        });
    };
    Effect::new(move |first: Option<()>| {
        changes::track();
        app.titles.track();
        app.sync.track();
        if first.is_none() {
            load();
            return;
        }
        if let Some(waiting) = timer.try_update_value(Option::take).flatten() {
            waiting.clear();
        }
        timer.set_value(set_timeout_with_handle(load, SETTLE).ok());
    });
    rows
}
