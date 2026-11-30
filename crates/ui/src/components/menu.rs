//! Overflow menus: an icon button that opens a short list of actions below it.

use leptos::either::Either;
use leptos::ev::{KeyboardEvent, MouseEvent};
use leptos::html;
use leptos::prelude::{
    AddAnyAttr, AriaAttributes, ChildrenFn, ClassAttribute, Effect, ElementChild, Get,
    GetUntracked, GlobalAttributes, IntoView, NodeRef, NodeRefAttribute, OnAttribute, RwSignal,
    Set, Show, Update, component, document, provide_context, use_context, view,
};
use wasm_bindgen::{JsCast as _, JsValue};
use web_sys::HtmlElement;

use super::{Icon, IconButton, aria_bool};
use crate::state::use_app;

/// Lets a [`MenuItem`] close the menu it sits in.
#[derive(Clone, Copy)]
struct MenuOpen(RwSignal<bool>);

/// An icon button opening a menu of [`MenuItem`]s. Escape, a tap outside and the Android
/// back button close it; the arrow keys move between items.
#[component]
pub fn Menu(
    /// What the button is called, such as "More".
    label: &'static str,
    /// Icon of the button; three dots by default.
    #[prop(optional)]
    icon: Option<&'static str>,
    /// The items.
    children: ChildrenFn,
) -> impl IntoView {
    let open = RwSignal::new(false);
    let list = NodeRef::<html::Div>::new();
    provide_context(MenuOpen(open));
    use_app().overlays.track(open);
    Effect::new(move |_| {
        if let Some(menu) = list.get() {
            focus_item(&menu, |_count, _current| 0);
        }
    });
    view! {
        <div class="wa-menu-anchor" on:keydown=move |event: KeyboardEvent| keys(&event, open, list)>
            <IconButton
                icon=icon.unwrap_or("more_vert")
                label=label
                attr:aria-haspopup="menu"
                attr:aria-expanded=move || aria_bool(open.get())
                on:click=move |_| open.update(|shown| *shown = !*shown)
            />
            <Show when=move || open.get()>
                <div class="wa-menu-scrim" on:click=move |_| open.set(false)></div>
                <div class="wa-menu" role="menu" aria-label=label node_ref=list>
                    {children()}
                </div>
            </Show>
        </div>
    }
}

/// One action of a [`Menu`]: add `on:click`, or give `href`. Choosing it closes the menu.
#[component]
pub fn MenuItem(
    /// What it does.
    label: &'static str,
    /// Leading icon name.
    #[prop(optional)]
    icon: Option<&'static str>,
    /// Makes it a link to this address.
    #[prop(optional, into)]
    href: Option<String>,
    /// Destructive look (error color).
    #[prop(optional)]
    danger: bool,
) -> impl IntoView {
    let open = use_context::<MenuOpen>();
    let close = move |_: MouseEvent| {
        if let Some(MenuOpen(shown)) = open {
            shown.set(false);
        }
    };
    let class = if danger {
        "wa-menu__item wa-menu__item--danger"
    } else {
        "wa-menu__item"
    };
    let icon = icon.map(|name| view! { <Icon name=name /> });
    match href {
        Some(href) => Either::Left(view! {
            <a class=class role="menuitem" href=href on:click=close>{icon}{label}</a>
        }),
        None => Either::Right(view! {
            <button type="button" class=class role="menuitem" on:click=close>{icon}{label}</button>
        }),
    }
}

fn keys(event: &KeyboardEvent, open: RwSignal<bool>, list: NodeRef<html::Div>) {
    if !open.get_untracked() {
        return;
    }
    let Some(menu) = list.get_untracked() else {
        return;
    };
    match event.key().as_str() {
        "Escape" => open.set(false),
        "ArrowDown" => focus_item(&menu, |count, current| {
            current.map_or(0, |at| (at + 1) % count)
        }),
        "ArrowUp" => focus_item(&menu, |count, current| {
            current.map_or(count - 1, |at| (at + count - 1) % count)
        }),
        _ => return,
    }
    event.prevent_default();
}

/// Focuses the item `pick(count, focused)` returns, among the menu's items.
fn focus_item(menu: &HtmlElement, pick: impl Fn(u32, Option<u32>) -> u32) {
    let Ok(items) = menu.query_selector_all("[role=menuitem]") else {
        return;
    };
    let count = items.length();
    if count == 0 {
        return;
    }
    let active = document().active_element().map(JsValue::from);
    let current = (0..count).find(|at| items.item(*at).map(JsValue::from) == active);
    let target = items
        .item(pick(count, current))
        .and_then(|node| node.dyn_into::<HtmlElement>().ok());
    if let Some(item) = target {
        let _focused: Result<(), JsValue> = item.focus();
    }
}
