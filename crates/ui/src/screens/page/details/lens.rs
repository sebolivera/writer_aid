//! The scene lens: what is around a dated page in story time. The scenes just before and
//! after it on the timeline, and the age then of the dated characters it links to.

use leptos::prelude::{
    ClassAttribute, CollectView, Effect, ElementChild, Get, IntoView, Memo, RwSignal, Set, With,
    component, view,
};
use leptos::task::spawn_local;
use wa_api::{GetLens, Lens, Neighbor};

use super::super::saver;
use super::super::session::PageState;
use super::super::text::shown_title;
use crate::components::ListItem;
use crate::screens::search::kit::page_href;
use crate::screens::timeline::text::distance;
use crate::state::use_app;

/// The lens, for a page with a date; nothing otherwise.
#[component]
pub fn SceneLens(
    /// The page on screen.
    state: PageState,
) -> impl IntoView {
    let app = use_app();
    let lens = RwSignal::new(Lens::default());
    let date = Memo::new(move |_| state.meta.with(|meta| meta.story_date.clone()));
    Effect::new(move |_| {
        let _after_each_save = saver::last();
        let dated = date.get();
        let Some(id) = state.id.get().filter(|_| dated.is_some()) else {
            lens.set(Lens::default());
            return;
        };
        spawn_local(async move {
            if let Ok(found) = app.call(&GetLens { id }).await {
                lens.set(found);
            }
        });
    });
    move || {
        let found = lens.get();
        let (previous, next, ages) = (found.previous, found.next, found.ages);
        let empty = previous.is_none() && next.is_none() && ages.is_empty();
        (!empty).then(|| {
            view! {
                <section class="wa-details__section wa-lens">
                    <h3 class="wa-details__title">"Around it in story time"</h3>
                    <div class="wa-list">
                        {previous.map(|near| neighbor(&near, true))}
                        {next.map(|near| neighbor(&near, false))}
                    </div>
                    {(!ages.is_empty()).then(|| view! {
                        <p class="wa-details__empty">"Ages then"</p>
                        <ul class="wa-lens__ages">
                            {ages.into_iter().map(|age| view! {
                                <li>
                                    <a class="wa-lens__who" href=page_href(age.page.id)>{shown_title(&age.page.title)}</a>
                                    <span class="wa-lens__age">{age.age}</span>
                                </li>
                            }).collect_view()}
                        </ul>
                    })}
                </section>
            }
        })
    }
}

fn neighbor(near: &Neighbor, before: bool) -> impl IntoView + use<> {
    let icon = if before {
        "arrow_back"
    } else {
        "chevron_right"
    };
    let supporting = distance(near.days, before);
    view! {
        <ListItem
            headline=shown_title(&near.page.title)
            supporting=supporting
            href=page_href(near.page.id)
            icon=icon
        />
    }
}
