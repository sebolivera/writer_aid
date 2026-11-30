//! The navigation rail of medium and expanded windows.

use leptos::prelude::{
    AriaAttributes, Children, ClassAttribute, ElementChild, IntoView, ViewFn, component, view,
};

/// The rail: a top slot (menu button, FAB), the destinations, and a bottom slot.
#[component]
pub fn NavRail(
    /// Above the destinations.
    #[prop(optional, into)]
    top: Option<ViewFn>,
    /// Pinned to the bottom edge.
    #[prop(optional, into)]
    end: Option<ViewFn>,
    /// The destinations: [`super::NavItem`]s with `rail`.
    children: Children,
) -> impl IntoView {
    view! {
        <nav class="wa-app__rail wa-rail" aria-label="Main">
            {top.map(|top| top.run())}
            {children()}
            {end.map(|end| view! { <div class="wa-rail__end wa-rail-end">{end.run()}</div> })}
        </nav>
    }
}
