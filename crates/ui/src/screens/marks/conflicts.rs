//! Marks sync kept as conflicts, in the sync panel: a link to the revision queue.

use leptos::prelude::{
    ClassAttribute, ElementChild, Get, IntoView, RwSignal, Set, component, view,
};
use leptos::task::spawn_local;
use wa_api::ListMarks;

use crate::screens::search::kit::count;
use crate::state::use_app;

/// "N marks kept from a sync conflict", while any wait to be done or deleted.
#[component]
pub fn MarkConflicts() -> impl IntoView {
    let app = use_app();
    let waiting = RwSignal::new(0_usize);
    spawn_local(async move {
        if let Ok(rows) = app.call(&ListMarks).await {
            waiting.set(
                rows.iter()
                    .filter(|row| row.conflict && row.done.is_none())
                    .count(),
            );
        }
    });
    move || {
        let marks = waiting.get();
        (marks > 0).then(|| {
            let text = count(marks, "mark kept from a sync conflict", "marks kept from a sync conflict");
            view! { <p class="wa-syncpanel__note"><a href="/marks">{text}</a>" (revision queue)"</p> }
        })
    }
}
