//! One binder row: fold toggle or status, title and synopsis (a link to the page), words,
//! and the button that opens the row's actions.

use leptos::either::EitherOf3;
use leptos::ev::MouseEvent;
use leptos::prelude::{
    AriaAttributes, ClassAttribute, ElementChild, Get, GlobalAttributes, IntoView, OnAttribute,
    RwSignal, Set, StyleAttribute, component, view,
};
use wasm_bindgen::JsCast as _;
use web_sys::Element;

use super::menu::RowMenu;
use super::state::{is_folded, toggle};
use super::tree::Row;
use crate::components::{Icon, StatusDot, aria_bool};
use crate::screens::page::text::{count, kind_icon, shown_title};
use crate::state::use_app;

/// The fold toggle of a row with children, else its status, else its kind's icon.
fn leading(row: &Row) -> impl IntoView + use<> {
    let id = row.page.id;
    match (row.children > 0, row.page.status) {
        (true, _) => EitherOf3::A(view! {
            <button
                type="button"
                class="wa-binder-row__twisty"
                aria-expanded=move || aria_bool(!is_folded(id))
                aria-label=move || if is_folded(id) { "Unfold" } else { "Fold" }
                on:click=move |_| toggle(id)
            >
                <Icon name="expand_more" />
            </button>
        }),
        (false, Some(status)) => EitherOf3::B(view! {
            <span class="wa-binder-row__lead"><StatusDot status=status /></span>
        }),
        (false, None) => EitherOf3::C(view! {
            <span class="wa-binder-row__lead"><Icon name=kind_icon(row.page.kind.as_str()) /></span>
        }),
    }
}

/// A row of the binder tree.
#[component]
pub fn BinderRow(
    /// What it shows.
    row: Row,
    /// Where its actions open.
    menu: RwSignal<Option<RowMenu>>,
) -> impl IntoView {
    let app = use_app();
    let id = row.page.id;
    let group = row.children > 0;
    let synopsis =
        (!group && !row.page.synopsis.trim().is_empty()).then(|| row.page.synopsis.clone());
    let words = if row.total == 0 {
        "—".to_owned()
    } else {
        count(row.total)
    };
    let leading = leading(&row);
    let title = shown_title(&row.page.title);
    let depth = format!("--wa-depth: {}", row.depth);
    let top = row.depth == 0 && group;
    let open = move |event: MouseEvent| {
        let anchor = event
            .current_target()
            .and_then(|target| target.dyn_into::<Element>().ok())
            .map(|button| button.get_bounding_client_rect());
        menu.set(Some(RowMenu::at(row.clone(), anchor.as_ref())));
    };
    view! {
        <div class="wa-binder-row" class:wa-binder-row--group=group class:wa-binder-row--top=top style=depth>
            {leading}
            <a
                class="wa-binder-row__link"
                href=format!("/page/{id}")
                aria-current=move || (app.current_page.get() == Some(id)).then_some("page")
            >
                <span class="wa-binder-row__title">{title}</span>
                {synopsis.map(|text| view! { <span class="wa-binder-row__synopsis">{text}</span> })}
            </a>
            <span class="wa-binder-row__words">{words}</span>
            <button
                type="button"
                class="wa-icon-btn wa-binder-row__more"
                aria-label="Page actions"
                title="Page actions"
                aria-haspopup="menu"
                on:click=open
            >
                <Icon name="more_vert" />
            </button>
        </div>
    }
}
