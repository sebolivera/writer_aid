//! Snackbars: the newest toast at the bottom of the screen.

use leptos::prelude::{
    AddAnyAttr, AriaAttributes, Callable, ClassAttribute, ElementChild, GlobalAttributes, IntoView,
    OnAttribute, component, view,
};

use super::IconButton;
use crate::state::{Toast, use_app};

/// Hosts the snackbar for [`crate::state::Toasts`]; mount it once, at the root.
#[component]
pub fn Snackbars() -> impl IntoView {
    let app = use_app();
    view! {
        <div class="wa-toasts" role="status" aria-live="polite">
            {move || app.toasts.newest().map(|toast| view! { <Snackbar toast=toast /> })}
        </div>
    }
}

/// One snackbar: the text, an optional action such as Undo, and a close button.
#[component]
fn Snackbar(
    /// What it shows.
    toast: Toast,
) -> impl IntoView {
    let app = use_app();
    let id = toast.id;
    let action = toast.action.map(|action| {
        view! {
            <button
                type="button"
                class="wa-snackbar__action"
                on:click=move |_| {
                    action.run.run(());
                    app.toasts.dismiss(id);
                }
            >
                {action.label}
            </button>
        }
    });
    view! {
        <div class="wa-snackbar wa-snackbar--float">
            <span class="wa-snackbar__text">{toast.text}</span>
            {action}
            <IconButton icon="close" label="Dismiss" on:click=move |_| app.toasts.dismiss(id) />
        </div>
    }
}
