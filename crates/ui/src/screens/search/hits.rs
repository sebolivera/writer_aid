//! The hits of a title search as links, with the "Create “…”" row.

use leptos::either::Either;
use leptos::prelude::{
    Callable, Callback, ClassAttribute, CollectView, ElementChild, Get, IntoView, OnAttribute,
    With, component, view,
};
use leptos_router::hooks::use_navigate;
use wa_api::TitleHit;

use super::kit::{kind_name, marked, page_href, page_mark};
use super::titles::{Choice, TitleSearch, open_choice};
use crate::components::Icon;
use crate::state::use_app;

/// The hits of a [`TitleSearch`] as links, then the "Create" row. `on_follow` runs when
/// one is chosen (a dialog closes itself with it).
#[component]
pub fn TitleResults(
    /// The search shown.
    search: TitleSearch,
    /// Runs after a row is chosen.
    #[prop(optional, into)]
    on_follow: Option<Callback<()>>,
) -> impl IntoView {
    let app = use_app();
    let navigate = use_navigate();
    let follow = move || {
        if let Some(callback) = on_follow {
            callback.run(());
        }
    };
    let rows = move || {
        search
            .hits
            .get()
            .into_iter()
            .enumerate()
            .map(|(at, hit)| hit_row(search, at, hit, follow))
            .collect_view()
    };
    let create = move || {
        let navigate = navigate.clone();
        search.offers_create().then(|| {
            let at = search.hits.with(Vec::len);
            let title = search.query.get().trim().to_owned();
            let shown = title.clone();
            let pick = move |_| {
                follow();
                open_choice(app, navigate.clone(), Choice::Create(title.clone()));
            };
            view! {
                <button
                    type="button"
                    class="wa-list-item wa-find__hit wa-find__create"
                    class:wa-find__hit--active=move || search.active.get() == at
                    on:click=pick
                >
                    <span class="wa-list-item__leading"><Icon name="add" /></span>
                    <span class="wa-list-item__text">
                        <span class="wa-list-item__headline">{format!("Create “{shown}”")}</span>
                        <span class="wa-list-item__supporting">"A new note with this title"</span>
                    </span>
                </button>
            }
        })
    };
    view! { <div class="wa-list wa-list--inset wa-find__list">{rows}{create}</div> }
}

/// One hit: kind or status, the title (or the alias that matched), the kind's name.
fn hit_row(
    search: TitleSearch,
    at: usize,
    hit: TitleHit,
    follow: impl Fn() + Copy + 'static,
) -> impl IntoView {
    let TitleHit {
        page,
        alias,
        ranges,
    } = hit;
    let kind = kind_name(page.kind.as_str());
    let leading = page_mark(page.status, page.kind.as_str());
    let (headline, supporting) = match alias {
        Some(alias) => (
            Either::Left(page.title),
            Some(
                view! { <span class="wa-list-item__supporting">"Also called " {marked(&alias, &ranges)}</span> },
            ),
        ),
        None => (Either::Right(marked(&page.title, &ranges)), None),
    };
    view! {
        <a
            class="wa-list-item wa-find__hit"
            class:wa-find__hit--active=move || search.active.get() == at
            href=page_href(page.id)
            on:click=move |_| follow()
        >
            <span class="wa-list-item__leading">{leading}</span>
            <span class="wa-list-item__text">
                <span class="wa-list-item__headline">{headline}</span>
                {supporting}
            </span>
            <span class="wa-list-item__trailing">{kind}</span>
        </a>
    }
}
