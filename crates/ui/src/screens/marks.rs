//! The revision queue (`/marks`): every open mark in manuscript order, filtered by kind
//! and chapter. A row opens the editor at its passage; done marks are kept, hidden.

pub mod conflicts;

use leptos::either::EitherOf3;
use leptos::prelude::{
    AddAnyAttr, AriaAttributes, Callable, Callback, ClassAttribute, CollectView, ElementChild, Get,
    GlobalAttributes, IntoView, Memo, OnAttribute, PropAttribute, RwSignal, Set, Signal, With,
    component, event_target_value, view,
};
use leptos::task::spawn_local;
use wa_api::{DeleteMark, ListMarks, MarkRow, SetMarkDone};
use wa_domain::{MarkKind, PageId};

use super::PaneBody;
use super::read::kinds::{kind_class, kind_name};
use super::search::kit::{count, page_at, page_href};
use crate::components::{Chip, ChipStyle, EmptyState, IconButton, TopBar};
use crate::state::{AppState, use_app};

/// What the queue shows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Filter {
    /// Only this kind.
    pub kind: Option<MarkKind>,
    /// Only this chapter.
    pub chapter: Option<PageId>,
    /// Done marks instead of open ones.
    pub done: bool,
}

impl Filter {
    /// Whether `row` passes.
    pub fn keeps(self, row: &MarkRow) -> bool {
        self.kind.is_none_or(|kind| kind == row.kind)
            && self
                .chapter
                .is_none_or(|chapter| row.chapter == Some(chapter))
            && row.done.is_some() == self.done
    }
}

/// The chapters of `rows`, once each, in order.
pub fn chapters(rows: &[MarkRow]) -> Vec<(PageId, String)> {
    let mut found: Vec<(PageId, String)> = Vec::new();
    for row in rows {
        if let Some(id) = row.chapter
            && !found.iter().any(|(seen, _)| *seen == id)
        {
            found.push((id, row.chapter_title.clone()));
        }
    }
    found
}

/// The revision queue.
#[component]
pub fn MarksScreen() -> impl IntoView {
    let app = use_app();
    let rows = RwSignal::new(None::<Vec<MarkRow>>);
    let filter = RwSignal::new(Filter::default());
    let reload = Callback::new(move |()| load(app, rows));
    load(app, rows);
    let shown = Memo::new(move |_| {
        let keep = filter.get();
        rows.with(|all| {
            all.as_ref().map(|all| {
                all.iter()
                    .filter(|row| keep.keeps(row))
                    .cloned()
                    .collect::<Vec<_>>()
            })
        })
    });
    let list = move || match shown.get() {
        None => EitherOf3::A(view! { <p class="wa-marks__count">"Opening the marks…"</p> }),
        Some(list) if list.is_empty() => EitherOf3::B(view! {
            <EmptyState icon="format_quote" title="Nothing to revise" body="Select text while reading to mark what needs work.">
                <a class="wa-btn wa-btn--tonal" href="/read">"Read the manuscript"</a>
            </EmptyState>
        }),
        Some(list) => EitherOf3::C(view! {
            <p class="wa-marks__count">{count(list.len(), "mark", "marks")}</p>
            <div class="wa-marks__list">
                {list.into_iter().map(|row| item(app, row, reload)).collect_view()}
            </div>
        }),
    };
    view! {
        <TopBar title="Revision queue" back="/">
            <IconButton icon="visibility" label="Read the manuscript" href="/read" />
        </TopBar>
        <PaneBody>
            <div class="wa-marks">
                <Filters filter=filter rows=rows />
                {list}
            </div>
        </PaneBody>
    }
}

/// Kind chips, the chapter menu and Open/Done.
#[component]
fn Filters(filter: RwSignal<Filter>, rows: RwSignal<Option<Vec<MarkRow>>>) -> impl IntoView {
    let kinds = core::iter::once(None)
        .chain(MarkKind::ALL.map(Some))
        .map(|kind| {
            let label = kind.map_or("All", kind_name);
            let on = move || filter.get().kind == kind;
            let pick = move |_| filter.set(Filter { kind, ..filter.get() });
            view! { <Chip variant=ChipStyle::Filter selected=Signal::derive(on) on:click=pick>{label}</Chip> }
        })
        .collect_view();
    let options = move || {
        let found = rows.with(|all| all.as_deref().map_or_default(chapters));
        found
            .into_iter()
            .map(|(id, title)| view! { <option value=id.to_string()>{title}</option> })
            .collect_view()
    };
    let chosen = move |event| {
        let chapter = event_target_value(&event).parse().ok();
        filter.set(Filter {
            chapter,
            ..filter.get()
        });
    };
    let done = move |yes: bool| {
        move |_| {
            filter.set(Filter {
                done: yes,
                ..filter.get()
            });
        }
    };
    view! {
        <div class="wa-marks__filters">
            <div class="wa-marks__kinds" role="group" aria-label="Kind">{kinds}</div>
            <div class="wa-marks__row">
                <select class="wa-marks__chapter" aria-label="Chapter" on:change=chosen>
                    <option value="" prop:selected=move || filter.get().chapter.is_none()>"Every chapter"</option>
                    {options}
                </select>
                <Chip variant=ChipStyle::Filter selected=Signal::derive(move || !filter.get().done) on:click=done(false)>"Open"</Chip>
                <Chip variant=ChipStyle::Filter selected=Signal::derive(move || filter.get().done) on:click=done(true)>"Done"</Chip>
            </div>
        </div>
    }
}

fn load(app: AppState, rows: RwSignal<Option<Vec<MarkRow>>>) {
    spawn_local(async move {
        match app.call(&ListMarks).await {
            Ok(list) => rows.set(Some(list)),
            Err(error) => app.toasts.error(&error),
        }
    });
}

/// One mark: its kind, passage and note; opens the editor there; Done and Delete.
fn item(app: AppState, row: MarkRow, reload: Callback<()>) -> impl IntoView {
    let id = row.id;
    let done = row.done.is_some();
    let href = row
        .at
        .map_or_else(|| page_href(row.page), |at| page_at(row.page, at));
    let href = (!row.page_gone).then_some(href);
    let (place, warning) = where_it_is(&row);
    let toggle = move |_| change(app, reload, Change::Done(id, !done));
    let delete = move |_| change(app, reload, Change::Delete(id));
    view! {
        <article class="wa-marks__item">
            <a class="wa-marks__text" href=href>
                <span class=format!("wa-markkind wa-markkind--tag {}", kind_class(row.kind))>
                    <span class="wa-markkind__dot"></span>
                    {kind_name(row.kind)}
                </span>
                <q class="wa-marks__quote">{row.quote}</q>
                {(!row.note.is_empty()).then(|| view! { <span class="wa-marks__note">{row.note}</span> })}
                <span class="wa-marks__meta">
                    {place}
                    {warning.map(|text| view! { <span class="wa-marks__detached">{text}</span> })}
                </span>
            </a>
            <div class="wa-marks__actions">
                <IconButton icon=if done { "undo" } else { "check" } label=if done { "Open again" } else { "Done" } on:click=toggle />
                <IconButton icon="delete" label="Delete mark" on:click=delete />
            </div>
        </article>
    }
}

/// The place line of a row, and what is wrong with it, if anything.
pub fn where_it_is(row: &MarkRow) -> (String, Option<&'static str>) {
    let place = if row.page_gone {
        "Page deleted".to_owned()
    } else if row.chapter_title.is_empty() || row.chapter == Some(row.page) {
        row.page_title.clone()
    } else {
        format!("{} · {}", row.chapter_title, row.page_title)
    };
    let warning = match (row.conflict, row.page_gone, row.at) {
        (true, _, _) => Some(" · Kept from a sync conflict"),
        (false, true, _) => Some(" · Its page was deleted"),
        (false, false, None) => Some(" · Text changed: passage not found"),
        (false, false, Some(_)) => None,
    };
    (place, warning)
}

/// A change made from the queue.
enum Change {
    Done(wa_domain::MarkId, bool),
    Delete(wa_domain::MarkId),
}

fn change(app: AppState, reload: Callback<()>, what: Change) {
    spawn_local(async move {
        let answer = match what {
            Change::Done(id, done) => app.call(&SetMarkDone { id, done }).await,
            Change::Delete(id) => app.call(&DeleteMark { id }).await,
        };
        match answer {
            Ok(()) => reload.run(()),
            Err(error) => app.toasts.error(&error),
        }
    });
}

#[cfg(test)]
mod tests;
