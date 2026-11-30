//! Modal dialogs on the native `<dialog>` element: focus stays inside, Escape closes them.

use leptos::ev::MouseEvent;
use leptos::html;
use leptos::prelude::{
    AriaAttributes, Children, ClassAttribute, Effect, ElementChild, Get, GetUntracked,
    GlobalAttributes, IntoView, NodeRef, NodeRefAttribute, OnAttribute, RwSignal, Set, TextProp,
    component, view,
};
use wasm_bindgen::JsValue;

use super::{Icon, next_id};
use crate::state::use_app;

/// A modal dialog with an optional icon and a headline. Put the body and a
/// `<div class="wa-dialog__actions">` with buttons inside. Escape, a tap on the scrim and
/// the Android back button close it by setting `open` to false.
#[component]
pub fn Dialog(
    /// Shown while true; set back to false when the dialog closes itself.
    open: RwSignal<bool>,
    /// The headline.
    #[prop(into)]
    headline: TextProp,
    /// An icon above the headline.
    #[prop(optional)]
    icon: Option<&'static str>,
    /// Body and actions.
    children: Children,
) -> impl IntoView {
    let node = NodeRef::<html::Dialog>::new();
    let id = next_id("dialog");
    let labelled = id.clone();
    show_modal_while(node, open);
    view! {
        <dialog
            class="wa-dialog"
            node_ref=node
            aria-labelledby=labelled
            on:close=move |_| open.set(false)
            on:click=move |event: MouseEvent| close_outside(node, &event, open)
        >
            {icon.map(|name| view! { <Icon name=name class="wa-dialog__icon" /> })}
            <h2 class="wa-dialog__headline" id=id>{move || headline.get()}</h2>
            {children()}
        </dialog>
    }
}

/// Shows `node` as a modal while `open` is true, and lets the back button close it.
pub fn show_modal_while(node: NodeRef<html::Dialog>, open: RwSignal<bool>) {
    use_app().overlays.track(open);
    Effect::new(move |_| {
        let wanted = open.get();
        let Some(dialog) = node.get() else {
            return;
        };
        if wanted && !dialog.open() {
            let _shown: Result<(), JsValue> = dialog.show_modal();
        } else if !wanted && dialog.open() {
            dialog.close();
        }
    });
}

/// Closes the dialog when a click lands on its scrim, outside its box.
pub fn close_outside(node: NodeRef<html::Dialog>, event: &MouseEvent, open: RwSignal<bool>) {
    let Some(dialog) = node.get_untracked() else {
        return;
    };
    let on_dialog = event
        .target()
        .is_some_and(|target| JsValue::from(target) == JsValue::from(dialog.clone()));
    if !on_dialog {
        return;
    }
    let rect = dialog.get_bounding_client_rect();
    let (x, y) = (f64::from(event.client_x()), f64::from(event.client_y()));
    if x < rect.left() || x > rect.right() || y < rect.top() || y > rect.bottom() {
        open.set(false);
    }
}
