//! The wiki: the story bible by kind in the list pane ([`WikiPane`]) and, on wide windows,
//! as cards in the main pane of `/wiki` ([`WikiScreen`]). One search box filters both.

pub mod cards;
pub mod names;
pub mod state;
pub mod text;

use leptos::prelude::{
    AddAnyAttr, AriaAttributes, Callable, Callback, ClassAttribute, CollectView, ElementChild, Get,
    IntoAny, IntoView, OnAttribute, PropAttribute, RwSignal, Show, Signal, Update, With, component,
    event_target_value, view,
};
use wa_api::{KindGroup, PageSummary, TitleEntry};
use wa_domain::{Behavior, KindKey, builtin};

pub use self::cards::WikiScreen;
use self::state::{new_label, query, set_query, use_create, use_groups};
use self::text::matches;
use crate::components::{Button, ButtonStyle, Icon, IconButton, ListItem, TopBar, aria_bool};
use crate::layout::{Place, use_shell};
use crate::screens::page::text::{initials, shown_title};
use crate::state::{WindowClass, use_app};

/// The search box shared by the pane and the cards.
#[component]
pub fn SearchBox() -> impl IntoView {
    view! {
        <label class="wa-wiki-search">
            <Icon name="search" />
            <input
                type="search"
                class="wa-wiki-search__input"
                placeholder="Find by name"
                aria-label="Find in the wiki by name"
                autocomplete="off"
                prop:value=query
                on:input=move |event| set_query(event_target_value(&event))
            />
        </label>
    }
}

/// The pages of a group that match the search, by title or alias.
pub fn shown_pages(group: &KindGroup, titles: &[TitleEntry], needle: &str) -> Vec<PageSummary> {
    group
        .pages
        .iter()
        .filter(|page| {
            let aliases = titles
                .iter()
                .find(|entry| entry.id == page.id)
                .map_or(&[][..], |e| &*e.aliases);
            matches(&page.title, aliases, needle)
        })
        .cloned()
        .collect()
}

/// The icon of a group (a note's when the template has none).
pub fn group_icon(group: &KindGroup) -> String {
    if group.icon.is_empty() {
        "sticky_note_2".to_owned()
    } else {
        group.icon.clone()
    }
}

/// An avatar with initials for characters, else the kind's icon.
pub fn avatar(kind: &KindKey, title: &str, icon: String) -> impl IntoView + use<> {
    if kind.as_str() == builtin::CHARACTER {
        view! { <span class="wa-avatar wa-wiki__avatar" aria-hidden="true">{initials(title)}</span> }.into_any()
    } else {
        view! { <span class="wa-wiki__icon"><Icon name=icon /></span> }.into_any()
    }
}

/// The list pane: every story-bible kind with its pages.
#[component]
pub fn WikiPane() -> impl IntoView {
    let app = use_app();
    let shell = use_shell();
    let groups = use_groups(app);
    let create = Callback::new(use_create(app));
    let boxed =
        move || !(shell.place.get() == Place::Wiki && app.window.get() != WindowClass::Compact);
    view! {
        <TopBar title="Wiki">
            <IconButton icon="person" label="Names to look at" href=names::HREF />
        </TopBar>
        <div class="wa-pane__body wa-wiki">
            <Show when=boxed>
                <div class="wa-wiki__search"><SearchBox /></div>
            </Show>
            <div class="wa-list wa-list--inset wa-wiki__relations">
                <ListItem headline="Relationships" supporting="Who is what to whom" icon="account_tree" href="/relationships" />
            </div>
            {move || groups.get().map(|groups| {
                groups.into_iter().map(|group| view! { <GroupList group=group create=create /> }).collect_view()
            })}
        </div>
    }
}

#[component]
fn GroupList(group: KindGroup, create: Callback<KindKey>) -> impl IntoView {
    let app = use_app();
    let template = group.behavior == Behavior::Template;
    let open = RwSignal::new(!template);
    let icon = group_icon(&group);
    let label = group.label.clone();
    let kind = group.kind.clone();
    let count = group.pages.len();
    let rows = move || {
        let needle = query();
        let pages = app
            .titles
            .with(|titles| shown_pages(&group, titles, &needle));
        let searching = !needle.trim().is_empty();
        (open.get() || searching).then(|| pages.iter().map(row).collect_view())
    };
    view! {
        <section class="wa-wiki-group">
            <header class="wa-wiki-group__head">
                <button type="button" class="wa-wiki-group__toggle" aria-expanded=move || aria_bool(open.get()) on:click=move |_| open.update(|o| *o = !*o)>
                    <Icon name=icon />
                    <h2 class="wa-wiki-group__title">{label}</h2>
                    <span class="wa-wiki-group__count">{count}</span>
                </button>
                {(!template).then(|| {
                    let name = new_label(&kind);
                    let kind = kind.clone();
                    view! {
                        <Button variant=ButtonStyle::Text icon="add" on:click=move |_| create.run(kind.clone())>{name}</Button>
                    }
                })}
            </header>
            <div class="wa-list wa-list--inset">{rows}</div>
        </section>
    }
}

fn row(page: &PageSummary) -> impl IntoView + use<> {
    let app = use_app();
    let id = page.id;
    let icon = crate::screens::page::text::kind_icon(page.kind.as_str()).to_owned();
    let kind = page.kind.clone();
    let title = shown_title(&page.title);
    let face = title.clone();
    let synopsis = (!page.synopsis.trim().is_empty()).then(|| page.synopsis.clone());
    view! {
        <ListItem
            headline=title
            supporting=synopsis
            href=format!("/page/{id}")
            current=Signal::derive(move || app.current_page.get() == Some(id))
            leading=move || avatar(&kind, &face, icon.clone())
        />
    }
}
