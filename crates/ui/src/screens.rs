//! Routed screens, one module per route.
//!
//! `binder` and `wiki` also provide the list pane; `desk::sync` also serves `/sync`.
//! See `SCREENS.md` next to this crate.

pub mod binder;
pub mod capture;
pub mod continuity;
pub mod desk;
pub mod gallery;
pub mod inbox;
pub mod marks;
pub mod page;
pub mod read;
pub mod relations;
pub mod search;
pub mod settings;
pub mod timeline;
pub mod unlock;
pub mod wiki;

use leptos::prelude::{Children, ClassAttribute, ElementChild, IntoView, component, view};

use crate::components::{EmptyState, join};

/// Shown for an address that matches no screen.
#[component]
pub fn NotFound() -> impl IntoView {
    view! {
        <main class="wa-not-found">
            <EmptyState icon="search" title="Nothing here" body="This address does not lead to a page.">
                <a class="wa-btn wa-btn--tonal" href="/">"Go to the desk"</a>
            </EmptyState>
        </main>
    }
}

/// The scrolling part of a pane, under its top bar.
#[component]
pub fn PaneBody(
    /// Extra classes, such as `wa-settings`.
    #[prop(optional)]
    class: &'static str,
    /// The content.
    children: Children,
) -> impl IntoView {
    view! { <div class=join("wa-pane__body", class)>{children()}</div> }
}
