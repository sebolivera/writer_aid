//! Focus and scrolling: keeps the focused field, its button and its error in view (above the
//! on-screen keyboard), and moves focus when a step changes or a form is refused.

use leptos::prelude::{document, request_animation_frame};
use wasm_bindgen::{JsCast as _, JsValue};
use web_sys::{Element, HtmlElement, ScrollIntoViewOptions, ScrollLogicalPosition};

/// The screens whose fields are kept in view (the editor and lists scroll by themselves).
const FORMS: &str = ".wa-unlock, .wa-settings";

/// Scrolls as little as needed to show `element`.
pub fn reveal(element: &Element) {
    let options = ScrollIntoViewOptions::new();
    options.set_block(ScrollLogicalPosition::Nearest);
    options.set_inline(ScrollLogicalPosition::Nearest);
    element.scroll_into_view_with_scroll_into_view_options(&options);
}

/// Shows an error and the button it belongs to, once it is laid out. The error wins.
pub fn reveal_error(error: web_sys::HtmlDivElement) {
    request_animation_frame(move || {
        if let Some(button) = submit_near(&error) {
            reveal(&button);
        }
        reveal(&error);
    });
}

/// Shows the button of the form being typed in, then its field. The field wins.
pub fn reveal_typing() {
    let Some(field) = typing_field().filter(|field| closest(field, FORMS).is_some()) else {
        return;
    };
    if let Some(button) = submit_near(&field) {
        reveal(&button);
    }
    reveal(&field);
}

/// Focuses the first refused field of the unlock screen, so its error is read out.
pub fn first_invalid() {
    request_animation_frame(|| focus(".wa-unlock [aria-invalid=\"true\"]"));
}

/// Focuses the new step's title, unless one of its fields took the focus.
pub fn step_title() {
    request_animation_frame(|| {
        let inside = document()
            .active_element()
            .is_some_and(|active| closest(&active, ".wa-unlock__step").is_some());
        if !inside {
            focus(".wa-unlock__title");
        }
    });
}

/// Focuses the field matching `selector` and shows it, unless the writer types elsewhere.
pub fn return_to(selector: &'static str) {
    request_animation_frame(move || {
        let elsewhere = typing_field().is_some_and(|field| closest(&field, selector).is_none());
        if !elsewhere {
            focus(&format!("{selector} .wa-field__input"));
            reveal_typing();
        }
    });
}

/// The text field that has the focus.
fn typing_field() -> Option<Element> {
    closest(&document().active_element()?, ".wa-field")
}

/// The submit button of the form (or sign-in) around `element`.
fn submit_near(element: &Element) -> Option<Element> {
    closest(element, "form, .wa-dropbox")?
        .query_selector("[type=\"submit\"]")
        .ok()
        .flatten()
}

fn closest(element: &Element, selector: &str) -> Option<Element> {
    element.closest(selector).ok().flatten()
}

fn focus(selector: &str) {
    let found = document().query_selector(selector).ok().flatten();
    if let Some(element) = found.and_then(|found| found.dyn_into::<HtmlElement>().ok()) {
        let _focused: Result<(), JsValue> = element.focus();
    }
}
