//! Search (`/search`): one field over three tabs, Titles (the quick switcher), Text and
//! Loose ends. `?q=` fills the field and `?tab=text` or `?tab=loose` opens a tab.

pub mod bar;
pub mod hits;
pub mod kit;
pub mod loose;
pub mod switcher;
pub mod text;
pub mod titles;

use leptos::either::Either;
use leptos::ev::KeyboardEvent;
use leptos::prelude::{
    AddAnyAttr, AriaAttributes, ClassAttribute, CollectView, ElementChild, Get, GetUntracked,
    GlobalAttributes, IntoAny, IntoView, OnAttribute, RwSignal, Set, component, view,
};
use leptos_router::hooks::{use_location, use_navigate};

use self::bar::SearchBar;
use self::hits::TitleResults;
use self::kit::{param, raw_param};
use self::loose::LooseTab;
use self::switcher::FIND_FIELD;
use self::text::TextTab;
use self::titles::{KeyOutcome, TitleSearch, open_choice};
use super::PaneBody;
use crate::components::{EmptyState, TopBar, aria_bool};
use crate::state::use_app;

/// Title hits asked for per query.
const TITLE_LIMIT: u32 = 20;

/// The tabs of the search screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tab {
    /// Titles and other names, as you type.
    Titles,
    /// Words anywhere in the text.
    Text,
    /// TKs and comments.
    Loose,
}

impl Tab {
    /// Every tab, in order.
    pub const ALL: [Self; 3] = [Self::Titles, Self::Text, Self::Loose];

    /// The tab a `?tab=` value names; Titles for anything else.
    pub fn from_param(value: Option<&str>) -> Self {
        match value {
            Some("text") => Self::Text,
            Some("loose") => Self::Loose,
            _ => Self::Titles,
        }
    }

    /// The tab's name.
    pub const fn label(self) -> &'static str {
        match self {
            Self::Titles => "Titles",
            Self::Text => "Text",
            Self::Loose => "Loose ends",
        }
    }

    /// What the field says on this tab.
    pub const fn hint(self) -> &'static str {
        match self {
            Self::Titles => "Find a page by title or other name",
            Self::Text => "Search the words",
            Self::Loose => "Narrow the loose ends",
        }
    }
}

/// The search screen.
#[component]
pub fn Search() -> impl IntoView {
    let app = use_app();
    let navigate = use_navigate();
    let address = use_location().search.get_untracked();
    let query = RwSignal::new(param(&address, "q").unwrap_or_default());
    let tab = RwSignal::new(Tab::from_param(raw_param(&address, "tab")));
    let titles = TitleSearch::new(app, query, TITLE_LIMIT);
    let keys = move |event: KeyboardEvent| {
        if tab.get_untracked() != Tab::Titles {
            return;
        }
        match titles.key(&event.key()) {
            KeyOutcome::Ignored => {},
            KeyOutcome::Handled => event.prevent_default(),
            KeyOutcome::Open(choice) => {
                event.prevent_default();
                open_choice(app, navigate.clone(), choice);
            },
        }
    };
    let panel = move || match tab.get() {
        Tab::Titles => view! { <TitlesPanel search=titles /> }.into_any(),
        Tab::Text => view! { <TextTab query=query /> }.into_any(),
        Tab::Loose => view! { <LooseTab query=query /> }.into_any(),
    };
    view! {
        <TopBar title="Search" />
        <PaneBody>
            <div class="wa-find">
                <SearchBar
                    query=query
                    label=move || tab.get().hint()
                    id=FIND_FIELD
                    autofocus=true
                    on:keydown=keys
                />
                <Tabs tab=tab />
                <div class="wa-find__panel" role="tabpanel" aria-label=move || tab.get().label()>
                    {panel}
                </div>
            </div>
        </PaneBody>
    }
}

/// The row of tabs.
#[component]
fn Tabs(tab: RwSignal<Tab>) -> impl IntoView {
    let buttons = Tab::ALL
        .into_iter()
        .map(|each| {
            view! {
                <button
                    type="button"
                    class="wa-tabs__tab"
                    role="tab"
                    aria-selected=move || aria_bool(tab.get() == each)
                    on:click=move |_| tab.set(each)
                >
                    {each.label()}
                </button>
            }
        })
        .collect_view();
    view! { <div class="wa-tabs wa-find__tabs" role="tablist" aria-label="Search in">{buttons}</div> }
}

/// The Titles tab: a hint until something is typed, then the hits.
#[component]
fn TitlesPanel(search: TitleSearch) -> impl IntoView {
    move || {
        if search.query.get().trim().is_empty() {
            Either::Left(view! {
                <EmptyState
                    icon="search"
                    title="Find a page"
                    body="Type part of a title or another name; Enter opens the first match. Ctrl+K opens this from anywhere."
                />
            })
        } else {
            Either::Right(view! { <TitleResults search=search /> })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Tab;

    #[test]
    fn tab_names_come_from_the_address() {
        assert_eq!(Tab::from_param(Some("loose")), Tab::Loose, "loose");
        assert_eq!(Tab::from_param(Some("text")), Tab::Text, "text");
        assert_eq!(Tab::from_param(Some("purple")), Tab::Titles, "unknown");
        assert_eq!(Tab::from_param(None), Tab::Titles, "none");
    }
}
