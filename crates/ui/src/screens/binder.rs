//! The binder: the manuscript tree in the list pane ([`BinderPane`]) and, on wide windows,
//! an outline of the whole book in the main pane of `/binder` ([`BinderScreen`]).

pub mod actions;
pub mod menu;
pub mod outline;
pub mod row;
pub mod state;
pub mod tree;

use std::rc::Rc;

use leptos::prelude::{
    AddAnyAttr, ClassAttribute, ElementChild, For, Get, GetUntracked, IntoAny, IntoView,
    LocalStorage, Memo, RwSignal, Show, StoredValue, With, WithUntracked, WithValue, component,
    view,
};
use leptos_router::NavigateOptions;
use leptos_router::hooks::use_navigate;
use wa_api::CreatePage;
use wa_domain::{KindKey, builtin};

use self::actions::Go;
use self::menu::{RowActions, RowMenu};
use self::row::BinderRow;
use self::state::{folded, use_outline};
use self::tree::{Outline, Row, place};
use crate::components::{Button, EmptyState, IconButton, Menu, MenuItem};
use crate::screens::page::text::{count, shown_title};
use crate::state::{AppState, use_app};

/// A navigation function kept in a component, so handlers stay `Copy`.
fn keep_go() -> StoredValue<Go, LocalStorage> {
    let navigate = use_navigate();
    StoredValue::new_local(Rc::new(move |path: &str| {
        navigate(path, NavigateOptions::default());
    }))
}

/// Creates a page of `kind` where [`place`] puts it, and opens it.
fn create(
    app: AppState,
    outline: RwSignal<Option<Outline>>,
    go: StoredValue<Go, LocalStorage>,
    kind: &str,
) {
    let Ok(kind) = KindKey::new(kind) else {
        return;
    };
    let call = outline.with_untracked(|outline| match outline {
        Some(outline) => place(outline, app.current_page.get_untracked(), &kind),
        None => CreatePage {
            kind,
            title: String::new(),
            parent: None,
            after: None,
        },
    });
    actions::create(app, call, go.with_value(Rc::clone));
}

/// The list pane: the manuscript tree.
#[component]
pub fn BinderPane() -> impl IntoView {
    let app = use_app();
    let outline = use_outline(app);
    let menu = RwSignal::new(None::<RowMenu>);
    let go = keep_go();
    let rows = Memo::new(move |_| {
        let folded = folded();
        outline.with(|outline| {
            outline.as_ref().map_or_else(Vec::new, |outline| {
                outline
                    .rows
                    .iter()
                    .filter(|row| !row.ancestors.iter().any(|id| folded.contains(id)))
                    .cloned()
                    .collect::<Vec<Row>>()
            })
        })
    });
    let empty = move || outline.with(|outline| outline.as_ref().is_some_and(|o| o.rows.is_empty()));
    view! {
        <BinderBar outline=outline go=go />
        <div class="wa-pane__body wa-binder">
            <Show when=empty>
                <Empty outline=outline go=go />
            </Show>
            <div class="wa-binder__rows">
                <For each=move || rows.get() key=|row| format!("{row:?}") children=move |row| view! { <BinderRow row=row menu=menu /> } />
            </div>
        </div>
        <RowActions menu=menu outline=outline />
    }
}

/// The pane's top bar: the book (a link to its page) with counts, and "New".
#[component]
fn BinderBar(
    outline: RwSignal<Option<Outline>>,
    go: StoredValue<Go, LocalStorage>,
) -> impl IntoView {
    let app = use_app();
    let overline = move || {
        outline.with(|outline| {
            let Some(outline) = outline else {
                return "Binder".to_owned();
            };
            let scenes = outline
                .rows
                .iter()
                .filter(|row| row.page.kind.as_str() == builtin::SCENE)
                .count();
            let words: u32 = outline
                .rows
                .iter()
                .filter(|row| row.depth == 0)
                .map(|row| row.total)
                .sum();
            format!("Binder · {scenes} scenes · {} words", count(words))
        })
    };
    let title = move || {
        outline.with(|outline| match outline.as_ref().and_then(|o| o.book.as_ref()) {
            Some(book) => view! { <a class="wa-binder-bar__book" href=format!("/page/{}", book.id)>{shown_title(&book.title)}</a> }.into_any(),
            None => "Manuscript".into_any(),
        })
    };
    view! {
        <header class="wa-topbar wa-binder-bar">
            <h1 class="wa-topbar__title">
                <span class="wa-topbar__overline">{overline}</span>
                {title}
            </h1>
            <div class="wa-topbar__actions">
                <IconButton icon="calendar_view_week" label="Timeline" href="/timeline" />
                <Menu label="New page" icon="add">
                    <MenuItem icon="segment" label="New scene" on:click=move |_| create(app, outline, go, builtin::SCENE) />
                    <MenuItem icon="article" label="New chapter" on:click=move |_| create(app, outline, go, builtin::CHAPTER) />
                    <MenuItem icon="bookmark" label="New part" on:click=move |_| create(app, outline, go, builtin::PART) />
                </Menu>
            </div>
        </header>
    }
}

/// The binder of a brand-new or emptied vault.
#[component]
fn Empty(outline: RwSignal<Option<Outline>>, go: StoredValue<Go, LocalStorage>) -> impl IntoView {
    let app = use_app();
    let has_book =
        move || outline.with(|outline| outline.as_ref().is_some_and(|o| o.book.is_some()));
    view! {
        <EmptyState
            icon="menu_book"
            title=move || if has_book() { "An empty book" } else { "Start your book" }
            body="Add chapters and scenes as they come. You can move them around any time."
        >
            {move || {
                let kind = if has_book() { builtin::CHAPTER } else { builtin::BOOK };
                let label = if has_book() { "New chapter" } else { "New book" };
                view! { <Button icon="add" on:click=move |_| create(app, outline, go, kind)>{label}</Button> }
            }}
        </EmptyState>
    }
}

/// The main pane at `/binder` on wide windows: the whole book as an outline of cards.
#[component]
pub fn BinderScreen() -> impl IntoView {
    view! { <outline::Board /> }
}
