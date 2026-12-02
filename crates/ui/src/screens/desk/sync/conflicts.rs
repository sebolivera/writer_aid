//! Conflict copies, listed with Open and Delete copy (to the trash, with Undo).
//!
//! When two devices change the same page, sync keeps the other version as a new page titled
//! "… (conflict copy)" and tagged `conflict`.

use leptos::either::EitherOf3;
use leptos::prelude::{
    AriaAttributes, Callback, ClassAttribute, CollectView, Effect, ElementChild, Get, GetValue,
    IntoView, OnAttribute, RwSignal, Set, SetValue, StoredValue, With, component, view,
};
use leptos::task::spawn_local;
use wa_api::{GetPage, RestorePage, TitleEntry, TrashPage};
use wa_domain::PageId;

use super::super::super::search::kit::{count, page_href, page_mark};
use crate::backend::LocalFuture;
use crate::components::Icon;
use crate::state::{AppState, use_app};

/// A desk card while conflict copies wait; "Review" opens the panel.
#[component]
pub fn ConflictsCard(
    /// Whether the panel is open.
    open: RwSignal<bool>,
) -> impl IntoView {
    let app = use_app();
    let waiting = move || {
        let named = app.titles.with(|titles| candidates(titles).len());
        let reported = app.sync.with(|status| {
            status
                .as_ref()
                .map_or(0, |s| usize::try_from(s.conflicts).unwrap_or(usize::MAX))
        });
        named.max(reported)
    };
    move || {
        let copies = waiting();
        (copies > 0).then(|| view! {
            <section class="wa-card wa-desk__card wa-desk__card--conflicts" aria-label="Conflict copies">
                <h3 class="wa-desk__card-title"><Icon name="sync_problem" />"Conflict copies"</h3>
                <p class="wa-desk__figure">{count(copies, "copy to review", "copies to review")}</p>
                <p class="wa-desk__card-text">"Two devices changed the same page. Both versions are kept."</p>
                <div class="wa-desk__card-actions">
                    <button type="button" class="wa-btn wa-btn--text" on:click=move |_| open.set(true)>"Review"</button>
                </div>
            </section>
        })
    }
}

/// How sync titles a conflict copy.
pub const SUFFIX: &str = "(conflict copy)";

/// The tag sync puts on a conflict copy.
pub const TAG: &str = "conflict";

/// One conflict copy.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConflictCopy {
    /// The copy.
    pub id: PageId,
    /// Its title.
    pub title: String,
    /// Its kind key.
    pub kind: String,
}

/// Pages whose title marks them as conflict copies; their tags are checked before listing.
pub fn candidates(titles: &[TitleEntry]) -> Vec<PageId> {
    titles
        .iter()
        .filter(|entry| entry.title.trim_end().ends_with(SUFFIX))
        .map(|entry| entry.id)
        .collect()
}

/// The candidates that are live pages tagged `conflict`.
fn scan(app: AppState, ids: Vec<PageId>) -> LocalFuture<Vec<ConflictCopy>> {
    Box::pin(async move {
        let mut found = Vec::new();
        for id in ids {
            let Ok(view) = app.call(&GetPage { id }).await else {
                continue;
            };
            let meta = &view.page.meta;
            if meta.trashed.is_none() && meta.tags.iter().any(|tag| tag == TAG) {
                found.push(ConflictCopy {
                    id,
                    title: meta.title.clone(),
                    kind: meta.kind.to_string(),
                });
            }
        }
        found
    })
}

/// The copies, each with Open and Delete copy; rechecked whenever the titles change.
#[component]
pub fn ConflictList(
    /// Set to false when a copy is opened.
    on_open: Option<RwSignal<bool>>,
) -> impl IntoView {
    let app = use_app();
    let copies = RwSignal::new(None::<Vec<ConflictCopy>>);
    let latest = StoredValue::new(0_u64);
    Effect::new(move |_| {
        let ids = app.titles.with(|titles| candidates(titles));
        let ticket = latest.get_value().wrapping_add(1);
        latest.set_value(ticket);
        spawn_local(async move {
            let found = scan(app, ids).await;
            if latest.get_value() == ticket {
                copies.set(Some(found));
            }
        });
    });
    move || match copies.get() {
        None => {
            EitherOf3::A(view! { <p class="wa-syncpanel__note">"Looking for conflict copies…"</p> })
        },
        Some(list) if list.is_empty() => EitherOf3::B(view! {
            <p class="wa-syncpanel__note">"None. When two devices change the same page, the other version waits here as a copy."</p>
        }),
        Some(list) => EitherOf3::C(view! {
            <p class="wa-syncpanel__note">"Open each copy next to its original, keep what you need, then delete the copy."</p>
            <div class="wa-syncpanel__copies">
                {list.into_iter().map(|copy| row(app, copy, on_open)).collect_view()}
            </div>
        }),
    }
}

/// One copy: a link to it and a delete button.
fn row(app: AppState, copy: ConflictCopy, on_open: Option<RwSignal<bool>>) -> impl IntoView {
    let id = copy.id;
    let delete = move |_| {
        spawn_local(async move {
            match app.call(&TrashPage { id }).await {
                Ok(()) => {
                    app.refresh_session();
                    let undo = Callback::new(move |()| restore(app, id));
                    app.toasts
                        .with_action("Conflict copy moved to the trash.", "Undo", undo);
                },
                Err(error) => app.toasts.error(&error),
            }
        });
    };
    let close = move |_| {
        if let Some(open) = on_open {
            open.set(false);
        }
    };
    view! {
        <div class="wa-syncpanel__copy">
            <span class="wa-syncpanel__copy-mark">{page_mark(None, &copy.kind)}</span>
            <span class="wa-syncpanel__copy-title">{copy.title}</span>
            <div class="wa-syncpanel__copy-actions">
                <a class="wa-btn wa-btn--text" href=page_href(id) on:click=close>"Open"</a>
                <button type="button" class="wa-btn wa-btn--text wa-syncpanel__delete" on:click=delete>
                    "Delete copy"
                </button>
            </div>
        </div>
    }
}

/// Takes a copy back out of the trash.
fn restore(app: AppState, id: PageId) {
    spawn_local(async move {
        match app.call(&RestorePage { id }).await {
            Ok(()) => app.refresh_session(),
            Err(error) => app.toasts.error(&error),
        }
    });
}

#[cfg(test)]
mod tests {
    use wa_api::TitleEntry;
    use wa_domain::{KindKey, PageId};

    use super::candidates;

    fn entry(byte: u8, title: &str) -> TitleEntry {
        TitleEntry {
            id: PageId::from_bytes([byte; 16]),
            title: title.to_owned(),
            kind: KindKey::new("scene").unwrap(),
            aliases: Vec::new(),
        }
    }

    #[test]
    fn copies_are_found_by_their_title() {
        let titles = [
            entry(1, "Night"),
            entry(2, "Night (conflict copy)"),
            entry(3, "On conflict"),
        ];
        assert_eq!(
            candidates(&titles),
            [PageId::from_bytes([2; 16])],
            "only the copy"
        );
    }
}
