//! Modal bottom sheets, on the native `<dialog>` element like [`super::Dialog`].

use leptos::ev::MouseEvent;
use leptos::html;
use leptos::prelude::{
    AriaAttributes, Children, ClassAttribute, ElementChild, GlobalAttributes, IntoView, NodeRef,
    NodeRefAttribute, OnAttribute, RwSignal, Set, TextProp, component, view,
};

use super::dialog::{close_outside, show_modal_while};
use super::next_id;

/// A sheet rising from the bottom edge, with a drag handle and a title. Escape, a tap
/// above it, the handle and the Android back button close it by setting `open` to false.
/// Its title takes the focus when it opens, so the handle shows no ring until Tab reaches it.
#[component]
pub fn BottomSheet(
    /// Shown while true; set back to false when the sheet closes itself.
    open: RwSignal<bool>,
    /// The title.
    #[prop(into)]
    title: TextProp,
    /// The content.
    children: Children,
) -> impl IntoView {
    let node = NodeRef::<html::Dialog>::new();
    let id = next_id("sheet");
    let labelled = id.clone();
    show_modal_while(node, open);
    view! {
        <dialog
            class="wa-sheet"
            node_ref=node
            aria-labelledby=labelled
            on:close=move |_| open.set(false)
            on:click=move |event: MouseEvent| close_outside(node, &event, open)
        >
            <button
                type="button"
                class="wa-sheet__handle"
                aria-label="Close"
                on:click=move |_| open.set(false)
            ></button>
            <h2 class="wa-sheet__title" id=id tabindex="-1" autofocus=true>{move || title.get()}</h2>
            {children()}
        </dialog>
    }
}
