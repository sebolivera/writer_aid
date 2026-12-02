//! The on-screen keyboard (touch screens): sets `--wa-keyboard-inset` on `<html>` and
//! [`AppState::keyboard`], which hides the navigation bar and lifts the thumb bar.
//!
//! With `interactive-widget=resizes-content` the page shrinks and the inset stays 0; the
//! keyboard then shows as a height drop while a text field has focus. Every change also
//! brings the focused form field back into view (a rotation may not count as a drop).

use leptos::prelude::{GetValue, Set, SetValue, StoredValue, document, window};
use wasm_bindgen::closure::Closure;
use wasm_bindgen::{JsCast as _, JsValue};
use web_sys::HtmlElement;

use super::focus;
use crate::state::AppState;

/// A height drop above this many pixels, with a text field focused, means a keyboard.
const DROP: f64 = 150.0;

/// Starts watching (only on coarse pointers: phones and tablets).
pub fn watch(app: AppState) {
    let coarse = window()
        .match_media("(pointer: coarse)")
        .ok()
        .flatten()
        .is_some_and(|query| query.matches());
    if !coarse {
        return;
    }
    let tallest = StoredValue::new((0.0_f64, 0.0_f64));
    let update = move || {
        measure(app, tallest);
        focus::reveal_typing();
    };
    for name in ["resize", "focusin", "focusout"] {
        let handler = Closure::<dyn FnMut()>::new(update).into_js_value();
        let _added: Result<(), JsValue> =
            window().add_event_listener_with_callback(name, handler.unchecked_ref());
    }
    if let Some(viewport) = window().visual_viewport() {
        let handler = Closure::<dyn FnMut()>::new(update).into_js_value();
        let _added: Result<(), JsValue> =
            viewport.add_event_listener_with_callback("resize", handler.unchecked_ref());
    }
}

/// Compares the window with the tallest height seen at this width, and with the visual
/// viewport, to tell whether a keyboard covers part of it.
fn measure(app: AppState, tallest: StoredValue<(f64, f64)>) {
    let number =
        |value: Result<JsValue, JsValue>| value.ok().and_then(|v| v.as_f64()).unwrap_or(0.0);
    let width = number(window().inner_width());
    let height = number(window().inner_height());
    let (seen_width, seen_height) = tallest.get_value();
    let baseline = if (seen_width - width).abs() < 1.0 {
        seen_height.max(height)
    } else {
        height
    };
    tallest.set_value((width, baseline));
    let covered = window().visual_viewport().map_or(0.0, |viewport| {
        (height - viewport.height() - viewport.offset_top()).max(0.0)
    });
    let open = editing() && (covered > 80.0 || height < baseline - DROP);
    set_inset(if open { covered } else { 0.0 });
    app.keyboard.set(open);
}

/// Whether focus is in something that takes typing.
fn editing() -> bool {
    document().active_element().is_some_and(|element| {
        let tag = element.tag_name();
        tag == "INPUT"
            || tag == "TEXTAREA"
            || element
                .dyn_ref::<HtmlElement>()
                .is_some_and(HtmlElement::is_content_editable)
    })
}

fn set_inset(pixels: f64) {
    let root = document()
        .document_element()
        .and_then(|root| root.dyn_into::<HtmlElement>().ok());
    if let Some(root) = root {
        let value = format!("{pixels:.0}px");
        let _set: Result<(), JsValue> = root.style().set_property("--wa-keyboard-inset", &value);
    }
}
