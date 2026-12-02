//! The error of an [`Attempt`], shown next to its button (shared with `screens/unlock`).

use leptos::html;
use leptos::prelude::{
    ClassAttribute, Effect, ElementChild, Get, GlobalAttributes, IntoView, NodeRef,
    NodeRefAttribute, component, view,
};

use crate::platform::focus;
use crate::state::attempt::Attempt;

/// The error of an [`Attempt`], read out and scrolled into view when it appears.
#[component]
pub fn AttemptError(
    /// Whose error.
    attempt: Attempt,
    /// The element's id, for the field's `described_by`.
    #[prop(optional)]
    id: Option<&'static str>,
) -> impl IntoView {
    let node = NodeRef::<html::Div>::new();
    Effect::new(move |_| {
        if attempt.error.get().is_some()
            && let Some(node) = node.get()
        {
            focus::reveal_error(node);
        }
    });
    view! {
        <div class="wa-attempt" role="alert" id=id node_ref=node>
            {move || attempt.error.get().map(|text| view! { <p class="wa-attempt__error">{text}</p> })}
        </div>
    }
}
