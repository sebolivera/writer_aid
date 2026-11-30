//! The on/off switch (a checkbox with `role="switch"`).

use leptos::prelude::{
    AriaAttributes, Callable, Callback, ClassAttribute, Get, GlobalAttributes, IntoView,
    OnAttribute, PropAttribute, Signal, component, event_target_checked, view,
};

/// A switch. Put it inside a `<label>` with visible text, or give it a `label`.
#[component]
pub fn Switch(
    /// Whether it is on.
    #[prop(into)]
    checked: Signal<bool>,
    /// Called with the new state.
    #[prop(into)]
    on_toggle: Callback<bool>,
    /// Accessible name when there is no visible label.
    #[prop(optional, into)]
    label: Option<String>,
) -> impl IntoView {
    view! {
        <input
            type="checkbox"
            role="switch"
            class="wa-switch"
            aria-label=label
            prop:checked=move || checked.get()
            on:change=move |event| on_toggle.run(event_target_checked(&event))
        />
    }
}
