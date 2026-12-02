//! The title of a step, with its Back arrow always in reach.

use leptos::prelude::{
    AddAnyAttr, ClassAttribute, ElementChild, GlobalAttributes, IntoView, TextProp, component, view,
};

use super::flow::Flow;
use crate::components::IconButton;
use crate::state::{use_app, use_linking};

/// Back and the title. The title takes the focus when its step appears.
#[component]
pub fn StepTitle(
    /// The screen's state.
    flow: Flow,
    /// The title's id, for `aria-labelledby`.
    id: &'static str,
    /// The title.
    #[prop(into)]
    title: TextProp,
) -> impl IntoView {
    let app = use_app();
    let linking = use_linking();
    let go_back = move |_| {
        flow.go_back(app, linking);
    };
    view! {
        <div class="wa-unlock__head">
            <IconButton icon="arrow_back" label="Back" on:click=go_back attr:disabled=move || flow.is_busy() />
            <h2 class="wa-unlock__title" id=id tabindex="-1">{move || title.get()}</h2>
        </div>
    }
}
