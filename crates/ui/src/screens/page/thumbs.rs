//! The thumb bar: writing tools above the phone keyboard while the text has focus. Its buttons
//! never take the focus, so the keyboard stays open.

use leptos::ev::{MouseEvent, PointerEvent};
use leptos::prelude::{
    AriaAttributes, Children, ClassAttribute, ElementChild, GlobalAttributes, IntoView,
    OnAttribute, component, document, view,
};
use wasm_bindgen::{JsCast as _, JsValue};
use web_sys::HtmlElement;

use super::editor::EditorRef;
use crate::components::Icon;

/// The bar; show it on compact windows while the editor has focus.
#[component]
pub fn ThumbBar(
    /// The editor the tools act on.
    editor: EditorRef,
) -> impl IntoView {
    view! {
        <div class="wa-thumbbar wa-page-thumbs" role="toolbar" aria-label="Writing tools">
            <div class="wa-page-thumbs__tools">
                <Tool editor=editor command="undo" label="Undo"><Icon name="undo" /></Tool>
                <Tool editor=editor command="redo" label="Redo"><Icon name="redo" /></Tool>
                <span class="wa-thumbbar__sep"></span>
                <Tool editor=editor command="emDash" label="Em dash">"—"</Tool>
                <Tool editor=editor command="quotes" label="Quotes">"“ ”"</Tool>
                <Tool editor=editor command="italic" label="Italic"><Icon name="format_italic" /></Tool>
                <Tool editor=editor command="tk" label="Mark TK" text=true>"TK"</Tool>
                <Tool editor=editor command="link" label="Link"><Icon name="link" /></Tool>
                <Tool editor=editor command="heading" label="Heading"><Icon name="title" /></Tool>
            </div>
            <button
                type="button"
                class="wa-thumbbar__btn wa-page-thumbs__hide"
                aria-label="Hide keyboard"
                title="Hide keyboard"
                on:pointerdown=|event: PointerEvent| event.prevent_default()
                on:mousedown=|event: MouseEvent| event.prevent_default()
                on:click=|_| hide_keyboard()
            >
                <Icon name="keyboard_hide" />
            </button>
        </div>
    }
}

/// One tool: runs an editor command without taking the focus.
#[component]
fn Tool(
    editor: EditorRef,
    command: &'static str,
    label: &'static str,
    #[prop(optional)] text: bool,
    children: Children,
) -> impl IntoView {
    view! {
        <button
            type="button"
            class="wa-thumbbar__btn"
            class:wa-thumbbar__btn--text=text
            aria-label=label
            title=label
            on:pointerdown=|event: PointerEvent| event.prevent_default()
            on:mousedown=|event: MouseEvent| event.prevent_default()
            on:click=move |_| editor.exec(command)
        >
            {children()}
        </button>
    }
}

/// Takes the focus out of the text, which closes the phone keyboard.
fn hide_keyboard() {
    let focused = document()
        .active_element()
        .and_then(|element| element.dyn_into::<HtmlElement>().ok());
    if let Some(element) = focused {
        let _blurred: Result<(), JsValue> = element.blur();
    }
}
