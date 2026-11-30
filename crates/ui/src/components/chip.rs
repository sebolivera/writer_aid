//! Chips: assist chips (an action or a link) and filter chips (a toggle).

use leptos::either::Either;
use leptos::prelude::{
    AriaAttributes, Children, ClassAttribute, ElementChild, Get, IntoView, MaybeProp, component,
    view,
};

use super::{Icon, aria_bool};

/// Kind of [`Chip`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ChipStyle {
    /// Starts an action or opens a link.
    #[default]
    Assist,
    /// Turns a filter on or off; set `selected`.
    Filter,
}

/// A chip. Filter chips show a check while `selected`; `href` makes a link.
/// Add `on:click` where it is used.
#[component]
pub fn Chip(
    /// Kind.
    #[prop(optional)]
    variant: ChipStyle,
    /// Leading icon name.
    #[prop(optional)]
    icon: Option<&'static str>,
    /// Filter state.
    #[prop(optional, into)]
    selected: MaybeProp<bool>,
    /// Makes it a link to this address.
    #[prop(optional, into)]
    href: Option<String>,
    /// The label.
    children: Children,
) -> impl IntoView {
    let filter = variant == ChipStyle::Filter;
    let class = if filter {
        "wa-chip wa-chip--filter"
    } else {
        "wa-chip wa-chip--assist"
    };
    let on = move || selected.get().unwrap_or(false);
    let leading = move || match icon {
        Some(name) => Some(view! { <Icon name=name /> }),
        None => (filter && on()).then(|| view! { <Icon name="check" /> }),
    };
    match href {
        Some(href) => Either::Left(view! { <a class=class href=href>{leading}{children()}</a> }),
        None => Either::Right(view! {
            <button
                type="button"
                class=class
                aria-pressed=move || filter.then(|| aria_bool(on()))
            >
                {leading}
                {children()}
            </button>
        }),
    }
}
