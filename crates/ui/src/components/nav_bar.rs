//! The bottom navigation bar (compact windows) and the destination item shared with the rail.

use leptos::prelude::{
    AriaAttributes, Children, ClassAttribute, ElementChild, Get, IntoView, MaybeProp, Signal,
    component, view,
};

use super::Icon;

/// The bottom navigation bar; children are [`NavItem`]s.
#[component]
pub fn NavBar(
    /// The destinations.
    children: Children,
) -> impl IntoView {
    view! { <nav class="wa-app__nav wa-navbar" aria-label="Main">{children()}</nav> }
}

/// One destination of the navigation bar, or of the rail with `rail`.
#[component]
pub fn NavItem(
    /// Where it leads.
    href: &'static str,
    /// Icon name.
    icon: &'static str,
    /// Its name under the icon.
    label: &'static str,
    /// Whether this is where the writer is (`aria-current="page"`).
    #[prop(into)]
    current: Signal<bool>,
    /// A count on the icon, hidden at zero.
    #[prop(optional, into)]
    badge: MaybeProp<u32>,
    /// Rail look instead of bar look.
    #[prop(optional)]
    rail: bool,
) -> impl IntoView {
    let (item, indicator) = if rail {
        ("wa-rail__item", "wa-rail__indicator")
    } else {
        ("wa-navbar__item", "wa-navbar__indicator")
    };
    view! {
        <a class=item href=href aria-current=move || current.get().then_some("page")>
            <span class=indicator>
                <Icon name=icon />
                {move || badge.get().filter(|count| *count > 0).map(|count| view! {
                    <span class="wa-badge wa-badge--count">{count}</span>
                })}
            </span>
            {label}
        </a>
    }
}
