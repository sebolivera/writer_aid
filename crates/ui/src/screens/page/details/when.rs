//! The page's place in story time: a date, or a range (a character's life), picked through
//! the story calendar. Saved like every other detail.

pub mod moment;

use leptos::prelude::{
    AddAnyAttr, ClassAttribute, CollectView, ElementChild, Get, GlobalAttributes, IntoView, Memo,
    RwSignal, Set, Show, With, component, view,
};
use leptos::task::spawn_local;
use wa_api::GetCalendar;
use wa_domain::{DAY_PARTS, StoryCalendar, StoryDate, StoryMoment, builtin};

use self::moment::{End, MomentPicker};
use super::super::session::PageState;
use crate::components::{Button, ButtonStyle, IconButton};
use crate::state::{AppState, use_app};

/// What the section calls a date, the start and the end on this kind of page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Words {
    /// The section title.
    pub title: &'static str,
    /// The start.
    pub start: &'static str,
    /// The end.
    pub end: &'static str,
    /// The button adding an end.
    pub add_end: &'static str,
}

/// The words for a page of `kind`: a life for characters, a date for the rest.
pub fn words(kind: &str) -> Words {
    if kind == builtin::CHARACTER {
        Words {
            title: "Life",
            start: "Born",
            end: "Died",
            add_end: "Add when they died",
        }
    } else {
        Words {
            title: "When in the story",
            start: "On",
            end: "Until",
            add_end: "Add an end",
        }
    }
}

/// Changes the story date on screen and saves it.
pub fn change(
    app: AppState,
    state: PageState,
    delayed: bool,
    f: impl FnOnce(&mut Option<StoryDate>),
) {
    state.edit(app, delayed, |meta| f(&mut meta.story_date));
}

/// The story calendar, loaded once per page screen.
pub fn calendar(app: AppState) -> RwSignal<StoryCalendar> {
    let calendar = RwSignal::new(StoryCalendar::default());
    spawn_local(async move {
        if let Ok(view) = app.call(&GetCalendar).await {
            calendar.set(view.calendar);
        }
    });
    calendar
}

/// The date section of the details.
#[component]
pub fn When(
    /// The page on screen.
    state: PageState,
) -> impl IntoView {
    let app = use_app();
    let calendar = calendar(app);
    let kind = Memo::new(move |_| {
        state.view.with(|view| {
            view.as_ref()
                .map_or_else(String::new, |shown| shown.page.meta.kind.to_string())
        })
    });
    let shown = Memo::new(move |_| words(&kind.get()));
    let dated = move || state.meta.with(|meta| meta.story_date.is_some());
    let start = move |_| change(app, state, false, |date| *date = Some(StoryDate::on(0)));
    let clear = move |_| change(app, state, false, |date| *date = None);
    view! {
        <section class="wa-details__section wa-when">
            <div class="wa-details__head">
                <h3 class="wa-details__title">{move || shown.get().title}</h3>
                <Show when=dated>
                    <IconButton icon="close" label="Remove the date" on:click=clear />
                </Show>
            </div>
            <Show
                when=dated
                fallback=move || view! {
                    <p class="wa-details__empty">"Not dated. A date puts the page on the timeline."</p>
                    <Button variant=ButtonStyle::Tonal icon="add" on:click=start>"Set a date"</Button>
                }
            >
                <Dated state=state calendar=calendar shown=shown />
            </Show>
        </section>
    }
}

/// The date as it reads, and a picker for its start and end.
#[component]
fn Dated(state: PageState, calendar: RwSignal<StoryCalendar>, shown: Memo<Words>) -> impl IntoView {
    let app = use_app();
    let ended = move || {
        state.meta.with(|meta| {
            meta.story_date
                .as_ref()
                .is_some_and(|date| date.end.is_some())
        })
    };
    let line = move || {
        state.meta.with(|meta| {
            let date = meta.story_date.as_ref()?;
            Some(calendar.with(|named| date.name(named)))
        })
    };
    let add_end = move |_| {
        change(app, state, false, |story| {
            if let Some(date) = story {
                date.end = Some(StoryMoment::on(date.start.day));
            }
        });
    };
    view! {
        <p class="wa-when__line">{line}</p>
        <MomentPicker state=state calendar=calendar end=End::Start label=Memo::new(move |_| shown.get().start) />
        <Show
            when=ended
            fallback=move || view! {
                <Button variant=ButtonStyle::Text icon="add" on:click=add_end>{move || shown.get().add_end}</Button>
            }
        >
            <MomentPicker state=state calendar=calendar end=End::End label=Memo::new(move |_| shown.get().end) />
        </Show>
        <a class="wa-when__link" href="/timeline">"Open the timeline"</a>
        <datalist id=moment::DAY_PARTS_LIST>
            {DAY_PARTS.iter().map(|(part, _)| view! { <option value=*part></option> }).collect_view()}
        </datalist>
    }
}
