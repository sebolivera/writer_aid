//! The wiki on wide windows (`/wiki`): each kind as a grid of cards with the page's first
//! facts ("Protagonist · Gullmere Archive") and the start of its text.

use std::collections::BTreeMap;

use leptos::prelude::{
    AddAnyAttr, AriaAttributes, Callable, Callback, ClassAttribute, CollectView, Effect,
    ElementChild, Get, IntoView, OnAttribute, RwSignal, Update, With, WithUntracked, component,
    view,
};
use leptos::task::spawn_local;
use wa_api::{GetPage, KindGroup, PageSummary};
use wa_domain::{Behavior, KindKey, PageId};

use super::state::{new_label, query, use_create, use_groups};
use super::text::{facts, snippet};
use super::{SearchBox, avatar, group_icon, shown_pages};
use crate::components::{Button, ButtonStyle, Icon, TopBar, aria_bool};
use crate::screens::page::text::{kind_icon, shown_title};
use crate::state::{AppState, use_app};

/// What a card shows under the title.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Detail {
    /// The first filled fields, or the synopsis.
    pub facts: String,
    /// The start of the text.
    pub snippet: String,
}

/// The main pane at `/wiki` on wide windows; phones show the list pane instead.
#[component]
pub fn WikiScreen() -> impl IntoView {
    let app = use_app();
    let groups = use_groups(app);
    let details = RwSignal::new(BTreeMap::<PageId, Detail>::new());
    let create = Callback::new(use_create(app));
    Effect::new(move |_| {
        let ids: Vec<PageId> = groups.with(|groups| {
            groups
                .iter()
                .flatten()
                .filter(|g| g.behavior != Behavior::Template)
                .flat_map(|g| g.pages.iter().map(|p| p.id))
                .collect()
        });
        for id in ids {
            load(app, id, details);
        }
    });
    view! {
        <TopBar title="Story bible" overline="Wiki">
            <a class="wa-btn wa-btn--tonal" href="/relationships"><Icon name="account_tree" />"Relationships"</a>
        </TopBar>
        <div class="wa-pane__body wa-wiki-board">
            <div class="wa-wiki-board__search"><SearchBox /></div>
            {move || groups.get().map(|groups| {
                groups.into_iter().map(|group| view! { <Board group=group details=details create=create /> }).collect_view()
            })}
        </div>
    }
}

/// Fetches one page and keeps what its card shows.
fn load(app: AppState, id: PageId, details: RwSignal<BTreeMap<PageId, Detail>>) {
    spawn_local(async move {
        let Ok(view) = app.call(&GetPage { id }).await else {
            return;
        };
        let detail = app.titles.with_untracked(|titles| {
            let found = view.template.as_ref().map_or_else(String::new, |spec| {
                facts(spec, &view.page.meta.fields, titles)
            });
            Detail {
                facts: if found.is_empty() {
                    view.page.meta.synopsis.clone()
                } else {
                    found
                },
                snippet: snippet(&view.page.body, titles),
            }
        });
        details.update(|details| {
            details.insert(id, detail);
        });
    });
}

#[component]
fn Board(
    group: KindGroup,
    details: RwSignal<BTreeMap<PageId, Detail>>,
    create: Callback<KindKey>,
) -> impl IntoView {
    let app = use_app();
    let template = group.behavior == Behavior::Template;
    let open = RwSignal::new(!template);
    let (icon, label, kind, count) = (
        group_icon(&group),
        group.label.clone(),
        group.kind.clone(),
        group.pages.len(),
    );
    let cards = move || {
        let needle = query();
        let pages = app
            .titles
            .with(|titles| shown_pages(&group, titles, &needle));
        let hidden = pages.is_empty() && !needle.trim().is_empty();
        let shown = open.get() || !needle.trim().is_empty();
        (shown && !hidden).then(|| pages.iter().map(|page| card(page, details)).collect_view())
    };
    let add = (!template).then(|| {
        let name = new_label(&kind);
        view! { <Button variant=ButtonStyle::Tonal icon="add" on:click=move |_| create.run(kind.clone())>{name}</Button> }
    });
    view! {
        <section class="wa-wiki-board__group">
            <header class="wa-wiki-group__head">
                <button type="button" class="wa-wiki-group__toggle" aria-expanded=move || aria_bool(open.get()) on:click=move |_| open.update(|o| *o = !*o)>
                    <Icon name=icon />
                    <h2 class="wa-wiki-group__title">{label}</h2>
                    <span class="wa-wiki-group__count">{count}</span>
                </button>
                {add}
            </header>
            <div class="wa-wiki-board__cards">{cards}</div>
        </section>
    }
}

fn card(page: &PageSummary, details: RwSignal<BTreeMap<PageId, Detail>>) -> impl IntoView + use<> {
    let id = page.id;
    let title = shown_title(&page.title);
    let face = avatar(&page.kind, &title, kind_icon(page.kind.as_str()).to_owned());
    let detail = move || details.with(|details| details.get(&id).cloned().unwrap_or_default());
    view! {
        <a class="wa-card wa-card--outlined wa-wiki-card" href=format!("/page/{id}")>
            <span class="wa-wiki-card__head">
                {face}
                <span class="wa-wiki-card__names">
                    <span class="wa-wiki-card__title">{title}</span>
                    <span class="wa-wiki-card__facts">{move || detail().facts}</span>
                </span>
            </span>
            <span class="wa-wiki-card__text">{move || detail().snippet}</span>
        </a>
    }
}
