//! The drafting status of a manuscript page: hue, fill and name.

use leptos::prelude::{
    AriaAttributes, ClassAttribute, Get, GlobalAttributes, IntoView, Signal, component, view,
};
use wa_domain::Status;

/// The status as a pie that fills clockwise (idea, draft, revised, final), named for
/// screen readers and in a tooltip.
#[component]
pub fn StatusDot(
    /// The status shown.
    #[prop(into)]
    status: Signal<Status>,
) -> impl IntoView {
    view! {
        <span
            class=move || format!("wa-status wa-status--{}", status_key(status.get()))
            role="img"
            aria-label=move || status_name(status.get())
            title=move || status_name(status.get())
        ></span>
    }
}

/// The status as the writer reads it: "Idea", "Draft", "Revised", "Final".
pub const fn status_name(status: Status) -> &'static str {
    match status {
        Status::Idea => "Idea",
        Status::Draft => "Draft",
        Status::Revised => "Revised",
        Status::Final => "Final",
    }
}

/// The class modifier of a status.
const fn status_key(status: Status) -> &'static str {
    match status {
        Status::Idea => "idea",
        Status::Draft => "draft",
        Status::Revised => "revised",
        Status::Final => "final",
    }
}
