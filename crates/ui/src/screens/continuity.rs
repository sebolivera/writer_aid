//! The continuity screen (`/continuity`): possible problems the backend found in memory.
//!
//! A filter by family, and "Hide" per finding: hidden findings are remembered by key (ids
//! only), in memory, until the vault locks.

pub mod card;
pub mod text;

use std::collections::BTreeSet;

use leptos::either::EitherOf3;
use leptos::prelude::{
    AddAnyAttr, ArcRwSignal, AriaAttributes, ClassAttribute, CollectView, ElementChild, Get,
    GlobalAttributes, IntoView, OnAttribute, RwSignal, Set, Update, With, component, view,
};
use leptos::task::spawn_local;
use wa_api::{Continuity, Finding};

use self::card::FindingCard;
use self::text::{FILTERS, Filter, shown};
use super::PaneBody;
use crate::components::{Chip, ChipStyle, EmptyState, TopBar};
use crate::state::use_app;

thread_local! {
    static HIDDEN: ArcRwSignal<BTreeSet<String>> = ArcRwSignal::new(BTreeSet::new());
}

/// The address of the screen.
pub const HREF: &str = "/continuity";

/// Hides the finding with `key` until the vault locks.
pub fn hide(key: &str) {
    HIDDEN.with(|set| set.update(|set| _ = set.insert(key.to_owned())));
}

/// Shows every hidden finding again; called when the vault locks.
pub fn forget() {
    HIDDEN.with(|set| {
        if set.with(|set| !set.is_empty()) {
            set.set(BTreeSet::new());
        }
    });
}

fn hidden() -> BTreeSet<String> {
    HIDDEN.with(Get::get)
}

/// The screen.
#[component]
pub fn ContinuityScreen() -> impl IntoView {
    let app = use_app();
    let found = RwSignal::new(None::<Vec<Finding>>);
    let filter = RwSignal::new(Filter::All);
    spawn_local(async move {
        match app.call(&Continuity).await {
            Ok(list) => found.set(Some(list)),
            Err(error) => app.toasts.error(&error),
        }
    });
    let body = move || {
        let Some(list) = found.get() else {
            return EitherOf3::A(view! { <p class="wa-lint__intro">"Reading the vault…"</p> });
        };
        let hidden = hidden();
        if shown(&list, Filter::All, &hidden).is_empty() {
            return EitherOf3::B(view! {
                <EmptyState icon="check" title="Nothing to check" body="No dangling links, dates or relationships stand out." />
                {unhide(&list, &hidden)}
            });
        }
        let current = match filter.get() {
            chosen if shown(&list, chosen, &hidden).is_empty() => Filter::All,
            chosen => chosen,
        };
        let cards = shown(&list, current, &hidden)
            .into_iter()
            .map(|it| view! { <FindingCard found=it /> })
            .collect_view();
        EitherOf3::C(view! {
            <p class="wa-lint__intro">"Possible slips, worked out from your pages. Many are on purpose: hide what is fine."</p>
            {chips(&list, &hidden, current, filter)}
            <div class="wa-lint__list">{cards}</div>
            {unhide(&list, &hidden)}
        })
    };
    view! {
        <TopBar title="Continuity" overline="Checks" back="/timeline" />
        <PaneBody>
            <div class="wa-lint">{body}</div>
        </PaneBody>
    }
}

/// One chip per family that has findings, with its count.
fn chips(
    list: &[Finding],
    hidden: &BTreeSet<String>,
    current: Filter,
    filter: RwSignal<Filter>,
) -> impl IntoView + use<> {
    let chips = FILTERS
        .into_iter()
        .filter_map(|(choice, label)| {
            let count = shown(list, choice, hidden).len();
            (count > 0).then(|| {
                view! {
                    <Chip
                        variant=ChipStyle::Filter
                        selected=current == choice
                        on:click=move |_| filter.set(choice)
                    >
                        {format!("{label} {count}")}
                    </Chip>
                }
            })
        })
        .collect_view();
    view! { <div class="wa-lint__filters" role="group" aria-label="Show">{chips}</div> }
}

/// "Show 2 hidden", when some of `list` are hidden.
fn unhide(list: &[Finding], hidden: &BTreeSet<String>) -> impl IntoView + use<> {
    let count = list.iter().filter(|it| hidden.contains(&it.key)).count();
    (count > 0).then(|| {
        view! {
            <button type="button" class="wa-btn wa-btn--text wa-lint__unhide" on:click=move |_| forget()>
                {format!("Show {count} hidden")}
            </button>
        }
    })
}
