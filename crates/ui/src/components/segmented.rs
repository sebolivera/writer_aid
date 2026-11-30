//! Segmented buttons: a row of connected toggles that picks one value.

use leptos::prelude::{
    AriaAttributes, Callable, Callback, ClassAttribute, CollectView, ElementChild, Get,
    GlobalAttributes, IntoView, OnAttribute, Signal, component, view,
};

use super::{Icon, aria_bool};

/// Picks one of a few values, such as System, Light or Dark.
#[component]
pub fn Segmented<T>(
    /// Names the group for screen readers.
    label: &'static str,
    /// The choices: value and visible text.
    options: Vec<(T, &'static str)>,
    /// The chosen value.
    #[prop(into)]
    selected: Signal<T>,
    /// Called with the value the writer picks.
    #[prop(into)]
    on_select: Callback<T>,
) -> impl IntoView
where
    T: Copy + PartialEq + Send + Sync + 'static,
{
    let buttons = options
        .into_iter()
        .map(|(value, text)| {
            let chosen = move || selected.get() == value;
            view! {
                <button
                    type="button"
                    class="wa-segmented__btn"
                    aria-pressed=move || aria_bool(chosen())
                    on:click=move |_| on_select.run(value)
                >
                    {move || chosen().then(|| view! { <Icon name="check" /> })}
                    {text}
                </button>
            }
        })
        .collect_view();
    view! { <div class="wa-segmented" role="group" aria-label=label>{buttons}</div> }
}
