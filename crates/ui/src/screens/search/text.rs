//! The Text tab: full-text hits with highlighted snippets, narrowed by kind.

use leptos::either::EitherOf3;
use leptos::prelude::{
    AddAnyAttr, AriaAttributes, ClassAttribute, CollectView, Effect, ElementChild, Get, GetValue,
    GlobalAttributes, IntoView, RwSignal, Set, SetValue, Signal, StoredValue, component, view,
};
use leptos::task::spawn_local;
use wa_api::{SearchText, TextHit};
use wa_domain::{KindKey, builtin};

use super::kit::{count, marked, page_href, page_mark};
use crate::components::{Chip, ChipStyle, EmptyState};
use crate::state::{AppState, use_app};

/// Hits asked for per query.
const LIMIT: u32 = 40;

/// The kind filters: label and the kinds it keeps (none means all).
const FILTERS: [(&str, &[&str]); 6] = [
    ("All", &[]),
    (
        "Manuscript",
        &[
            builtin::BOOK,
            builtin::PART,
            builtin::CHAPTER,
            builtin::SCENE,
        ],
    ),
    ("Characters", &[builtin::CHARACTER]),
    ("Places", &[builtin::PLACE]),
    ("Lore", &[builtin::LORE]),
    ("Notes", &[builtin::NOTE]),
];

/// The kinds of filter `at`; all kinds for an unknown one.
fn kinds_of(at: usize) -> Vec<KindKey> {
    FILTERS.get(at).map_or_default(|(_label, kinds)| {
        kinds
            .iter()
            .filter_map(|kind| KindKey::new(kind).ok())
            .collect()
    })
}

/// The Text tab for `query`.
#[component]
pub fn TextTab(
    /// What the writer typed.
    query: RwSignal<String>,
) -> impl IntoView {
    let filter = RwSignal::new(0_usize);
    let hits = follow_text(use_app(), query, filter);
    let chips = FILTERS
        .iter()
        .enumerate()
        .map(|(at, (label, _kinds))| {
            view! {
                <Chip
                    variant=ChipStyle::Filter
                    selected=Signal::derive(move || filter.get() == at)
                    on:click=move |_| filter.set(at)
                >
                    {*label}
                </Chip>
            }
        })
        .collect_view();
    view! {
        <div class="wa-chip-set wa-find__chips" role="group" aria-label="Kinds">{chips}</div>
        {move || match hits.get() {
            None => EitherOf3::A(view! {
                <EmptyState icon="search" title="Search the words" body="Find any line in your scenes, sheets and notes." />
            }),
            Some(found) if found.is_empty() => EitherOf3::B(view! {
                <EmptyState icon="search" title="Nothing found" body="No page holds all those words. Try fewer, or another kind." />
            }),
            Some(found) => EitherOf3::C(view! {
                <p class="wa-find__count">{count(found.len(), "page", "pages")}</p>
                <div class="wa-list wa-list--inset wa-find__list">
                    {found.into_iter().map(text_row).collect_view()}
                </div>
            }),
        }}
    }
}

/// Hits for `query` within the kinds of `filter`, newest reply only; `None` until something
/// is typed.
fn follow_text(
    app: AppState,
    query: RwSignal<String>,
    filter: RwSignal<usize>,
) -> RwSignal<Option<Vec<TextHit>>> {
    let hits = RwSignal::new(None);
    let latest = StoredValue::new(0_u64);
    Effect::new(move |_| {
        let text = query.get();
        let kinds = kinds_of(filter.get());
        let ticket = latest.get_value().wrapping_add(1);
        latest.set_value(ticket);
        if text.trim().is_empty() {
            hits.set(None);
            return;
        }
        spawn_local(async move {
            let call = SearchText {
                query: text,
                kinds,
                limit: LIMIT,
            };
            let reply = app.call(&call).await;
            if latest.get_value() == ticket {
                match reply {
                    Ok(found) => hits.set(Some(found)),
                    Err(error) => app.toasts.error(&error),
                }
            }
        });
    });
    hits
}

/// One hit: the page and the snippet around the first match.
fn text_row(hit: TextHit) -> impl IntoView {
    let TextHit {
        page,
        snippet,
        ranges,
    } = hit;
    view! {
        <a class="wa-list-item wa-find__hit wa-find__text" href=page_href(page.id)>
            <span class="wa-list-item__leading">{page_mark(page.status, page.kind.as_str())}</span>
            <span class="wa-list-item__text">
                <span class="wa-list-item__headline">{page.title}</span>
                <span class="wa-find__snippet">{marked(&snippet, &ranges)}</span>
            </span>
        </a>
    }
}
