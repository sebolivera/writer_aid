//! The timeline (`/timeline`): dated scenes in story order, with the days between them,
//! then the scenes without a date. The calendar editor lives in `calendar`.

pub mod calendar;
pub mod text;

use leptos::either::EitherOf3;
use leptos::prelude::{
    AriaAttributes, ClassAttribute, CollectView, ElementChild, Get, IntoView, RwSignal, Set,
    component, view,
};
use leptos::task::spawn_local;
use wa_api::{GetTimeline, PageSummary, Timeline, TimelineEntry};

use self::text::{gap_words, shown_when};
use super::PaneBody;
use super::search::kit::page_href;
use crate::components::{EmptyState, IconButton, TopBar};
use crate::screens::page::text::shown_title;
use crate::state::use_app;

/// The timeline screen.
#[component]
pub fn TimelineScreen() -> impl IntoView {
    let app = use_app();
    let line = RwSignal::new(None::<Timeline>);
    spawn_local(async move {
        match app.call(&GetTimeline).await {
            Ok(timeline) => line.set(Some(timeline)),
            Err(error) => app.toasts.error(&error),
        }
    });
    let body = move || match line.get() {
        None => EitherOf3::A(view! { <p class="wa-timeline__note">"Opening the timeline…"</p> }),
        Some(timeline) if timeline.dated.is_empty() => EitherOf3::B(view! {
            <EmptyState
                icon="calendar_view_week"
                title="Nothing on the timeline yet"
                body="Give a scene a story date in its details, and it shows here in story order."
            >
                <a class="wa-btn wa-btn--tonal" href="/timeline/calendar">"Set up a calendar"</a>
            </EmptyState>
            {undated(timeline.undated)}
        }),
        Some(timeline) => EitherOf3::C(view! {
            <ol class="wa-timeline__list">
                {timeline.dated.into_iter().map(entry).collect_view()}
            </ol>
            {undated(timeline.undated)}
        }),
    };
    view! {
        <TopBar title="Timeline" overline="Story order" back="/binder">
            <IconButton icon="check" label="Continuity" href="/continuity" />
            <IconButton icon="settings" label="Story calendar" href="/timeline/calendar" />
        </TopBar>
        <PaneBody>
            <div class="wa-timeline">{body}</div>
        </PaneBody>
    }
}

/// One dated page, after the gap that leads to it.
fn entry(entry: TimelineEntry) -> impl IntoView {
    let TimelineEntry {
        page,
        date,
        when,
        gap,
    } = entry;
    let same_day = gap == Some(0);
    let gap = gap.filter(|days| *days > 0).map(|days| {
        view! { <li class="wa-timeline__gap" aria-hidden="true">{gap_words(days)}</li> }
    });
    let class = if same_day {
        "wa-timeline__item wa-timeline__item--same"
    } else {
        "wa-timeline__item"
    };
    let synopsis = (!page.synopsis.is_empty()).then(|| {
        view! { <span class="wa-timeline__synopsis">{page.synopsis.clone()}</span> }
    });
    view! {
        {gap}
        <li class=class>
            <a class="wa-timeline__card" href=page_href(page.id)>
                <span class="wa-timeline__when">{shown_when(&date, &when, same_day)}</span>
                <span class="wa-timeline__title">{shown_title(&page.title)}</span>
                {synopsis}
            </a>
        </li>
    }
}

/// Scenes without a date, in binder order.
fn undated(pages: Vec<PageSummary>) -> impl IntoView {
    (!pages.is_empty()).then(|| {
        view! {
            <section class="wa-timeline__undated">
                <h2 class="wa-timeline__heading">"Not dated yet"</h2>
                <p class="wa-timeline__note">"Set a story date in a scene's details to place it above."</p>
                <ul class="wa-timeline__plain">
                    {pages.into_iter().map(|page| view! {
                        <li><a class="wa-timeline__link" href=page_href(page.id)>{shown_title(&page.title)}</a></li>
                    }).collect_view()}
                </ul>
            </section>
        }
    })
}
