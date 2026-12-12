//! The actions of one binder row: read from here, new pages, moves, status, plain-text backup, trash.
//!
//! The menu sits next to its button and opens upward near the bottom of the window; Escape,
//! a tap outside and the Android back button close it.

pub mod items;

use std::rc::Rc;

use leptos::ev::KeyboardEvent;
use leptos::html;
use leptos::prelude::{
    AriaAttributes, ClassAttribute, Effect, ElementChild, Get, GetUntracked, GlobalAttributes,
    IntoView, LocalStorage, NodeRef, NodeRefAttribute, OnAttribute, RwSignal, Set, Show,
    StoredValue, StyleAttribute, With, WithUntracked, WithValue, component, view, window,
};
use leptos_router::NavigateOptions;
use leptos_router::hooks::use_navigate;
use wasm_bindgen::{JsCast as _, JsValue};
use web_sys::{DomRect, HtmlElement};

use self::items::{StatusPick, backups, creations, moves};
use super::actions::{self, Go};
use super::tree::{Outline, Row};
use crate::components::Icon;
use crate::screens::settings::backup::{Ask, BackupDialog};
use crate::state::{AppState, use_app};

/// An open row menu: the row, and where the menu sits.
#[derive(Clone, Debug)]
pub struct RowMenu {
    /// The row it acts on.
    pub row: Row,
    /// Its position, as inline CSS.
    pub style: String,
}

impl RowMenu {
    /// A menu for `row` next to the button at `anchor`, opening up in the lower half.
    pub fn at(row: Row, anchor: Option<&DomRect>) -> Self {
        let size =
            |value: Result<JsValue, JsValue>| value.ok().and_then(|v| v.as_f64()).unwrap_or(0.0);
        let (width, height) = (size(window().inner_width()), size(window().inner_height()));
        let style = anchor.map_or_else(String::new, |rect| {
            let right = (width - rect.right()).max(8.0);
            if rect.top() > height / 2.0 {
                let bottom = height - rect.top() + 4.0;
                format!(
                    "right:{right:.0}px;bottom:{bottom:.0}px;max-height:{:.0}px",
                    rect.top() - 12.0
                )
            } else {
                let top = rect.bottom() + 4.0;
                format!(
                    "right:{right:.0}px;top:{top:.0}px;max-height:{:.0}px",
                    height - top - 8.0
                )
            }
        });
        Self { row, style }
    }
}

/// The menu host; put one in the binder.
#[component]
pub fn RowActions(
    /// The open menu, if any.
    menu: RwSignal<Option<RowMenu>>,
    /// The binder, to tell whether the open page sits under a row.
    outline: RwSignal<Option<Outline>>,
) -> impl IntoView {
    let app = use_app();
    let open = RwSignal::new(false);
    app.overlays.track(open);
    Effect::new(move |_| {
        let shown = menu.with(Option::is_some);
        if open.get_untracked() != shown {
            open.set(shown);
        }
    });
    Effect::new(move |_| {
        if !open.get() && menu.with_untracked(Option::is_some) {
            menu.set(None);
        }
    });
    let backup = RwSignal::new(None::<Ask>);
    let navigate = use_navigate();
    let go: StoredValue<Go, LocalStorage> = StoredValue::new_local(Rc::new(move |path: &str| {
        navigate(path, NavigateOptions::default());
    }));
    view! {
        <Show when=move || menu.with(Option::is_some)>
            <div class="wa-menu-scrim" on:click=move |_| menu.set(None)></div>
            {move || menu.get().map(|shown| view! { <Body shown=shown menu=menu outline=outline go=go backup=backup /> })}
        </Show>
        <BackupDialog ask=backup />
    }
}

#[component]
fn Body(
    shown: RowMenu,
    menu: RwSignal<Option<RowMenu>>,
    outline: RwSignal<Option<Outline>>,
    go: StoredValue<Go, LocalStorage>,
    backup: RwSignal<Option<Ask>>,
) -> impl IntoView {
    let app = use_app();
    let node = NodeRef::<html::Div>::new();
    node.on_load(|el| {
        let first = el.query_selector("[role^=menuitem]").ok().flatten();
        if let Some(item) = first.and_then(|item| item.dyn_into::<HtmlElement>().ok()) {
            let _focused: Result<(), JsValue> = item.focus();
        }
    });
    let RowMenu { row, style } = shown;
    let close = move || menu.set(None);
    let keys = move |event: KeyboardEvent| {
        if event.key() == "Escape" {
            event.prevent_default();
            close();
        }
    };
    let below = open_below(app, outline, &row);
    let trash_id = row.page.id;
    let trash = move |_| {
        close();
        actions::trash(app, trash_id, below, go.with_value(Rc::clone));
    };
    let created = creations(app, &row, menu, go);
    let moved = moves(app, &row, menu);
    let saved = backups(&row, menu, backup);
    let read_id = row.page.id;
    let read = move |_| {
        close();
        go.with_value(|go| go(&format!("/read?from={read_id}")));
    };
    view! {
        <div class="wa-menu wa-binder-menu" role="menu" aria-label="Page actions" style=style node_ref=node on:keydown=keys>
            <button type="button" role="menuitem" class="wa-menu__item" on:click=read>
                <Icon name="visibility" />
                "Read from here"
            </button>
            <hr class="wa-menu__divider" />
            {created}
            <hr class="wa-menu__divider" />
            {moved}
            <hr class="wa-menu__divider" />
            <StatusPick app=app id=row.page.id current=row.page.status menu=menu />
            {saved}
            <hr class="wa-menu__divider" />
            <button type="button" role="menuitem" class="wa-menu__item wa-menu__item--danger" on:click=trash>
                <Icon name="delete" />
                "Move to trash"
            </button>
        </div>
    }
}

/// Whether the open page is `row` or inside it.
fn open_below(app: AppState, outline: RwSignal<Option<Outline>>, row: &Row) -> bool {
    let Some(open) = app.current_page.get_untracked() else {
        return false;
    };
    open == row.page.id
        || outline.with_untracked(|outline| {
            outline.as_ref().is_some_and(|outline| {
                outline
                    .rows
                    .iter()
                    .any(|r| r.page.id == open && r.ancestors.contains(&row.page.id))
            })
        })
}
