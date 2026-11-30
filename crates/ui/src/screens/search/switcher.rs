//! The quick switcher: Ctrl+K (Cmd+K on a Mac) opens a dialog to jump to a page by title.
//! On `/search` the same keys focus the search field instead.
//!
//! Mount [`QuickSwitcher`] once in the shell. Each mounted copy listens on the window, and a
//! copy ignores a key press another one already took, so extra copies are harmless.

use leptos::ev::{self, KeyboardEvent};
use leptos::prelude::{
    AddAnyAttr, Callback, ClassAttribute, Effect, ElementChild, Get, GetUntracked, IntoView,
    RwSignal, Set, component, document, on_cleanup, view, window_event_listener,
};
use leptos_router::hooks::{use_location, use_navigate};
use wasm_bindgen::{JsCast as _, JsValue};
use web_sys::HtmlInputElement;

use super::bar::SearchBar;
use super::hits::TitleResults;
use super::titles::{KeyOutcome, TitleSearch, open_choice};
use crate::components::Dialog;
use crate::state::use_app;

/// The id of the search screen's field.
pub const FIND_FIELD: &str = "wa-find-field";

/// Hits shown in the dialog.
const LIMIT: u32 = 6;

/// The modifier keys held with a key.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Held {
    /// Only Ctrl, or only Cmd on a Mac.
    Command,
    /// Ctrl or Cmd together with Alt or Shift.
    CommandAndMore,
    /// Neither Ctrl nor Cmd.
    Other,
}

impl Held {
    /// The modifiers of a key press.
    fn of(event: &KeyboardEvent) -> Self {
        match (
            event.ctrl_key() || event.meta_key(),
            event.alt_key() || event.shift_key(),
        ) {
            (true, false) => Self::Command,
            (true, true) => Self::CommandAndMore,
            (false, _) => Self::Other,
        }
    }
}

/// Whether a key press is the switcher shortcut: Ctrl+K, or Cmd+K on a Mac.
pub fn is_shortcut(key: &str, held: Held) -> bool {
    held == Held::Command && key.eq_ignore_ascii_case("k")
}

/// Listens for the shortcut and hosts the dialog.
#[component]
pub fn QuickSwitcher() -> impl IntoView {
    let app = use_app();
    let navigate = use_navigate();
    let pathname = use_location().pathname;
    let open = RwSignal::new(false);
    let query = RwSignal::new(String::new());
    let search = TitleSearch::new(app, query, LIMIT);
    let handle = window_event_listener(ev::keydown, move |event| {
        if !is_shortcut(&event.key(), Held::of(&event)) || event.default_prevented() {
            return;
        }
        event.prevent_default();
        if pathname.get_untracked() == "/search" {
            focus_find_field();
        } else {
            open.set(true);
        }
    });
    on_cleanup(move || handle.remove());
    Effect::new(move |_| {
        if !open.get() {
            query.set(String::new());
        }
    });
    let keys = move |event: KeyboardEvent| match search.key(&event.key()) {
        KeyOutcome::Ignored => {},
        KeyOutcome::Handled => event.prevent_default(),
        KeyOutcome::Open(choice) => {
            event.prevent_default();
            open.set(false);
            open_choice(app, navigate.clone(), choice);
        },
    };
    view! {
        <Dialog open=open headline="Go to a page">
            <div class="wa-switcher">
                <SearchBar query=query label="Title or other name" autofocus=true on:keydown=keys />
                <TitleResults search=search on_follow=Callback::new(move |()| open.set(false)) />
                <p class="wa-switcher__hint">"Enter opens · arrows move · Esc closes"</p>
            </div>
        </Dialog>
    }
}

/// Focuses the search screen's field and selects what it holds.
pub fn focus_find_field() {
    let field = document()
        .get_element_by_id(FIND_FIELD)
        .and_then(|element| element.dyn_into::<HtmlInputElement>().ok());
    if let Some(field) = field {
        let _focused: Result<(), JsValue> = field.focus();
        field.select();
    }
}

#[cfg(test)]
mod tests {
    use super::{Held, is_shortcut};

    #[test]
    fn ctrl_or_cmd_k_only() {
        assert!(is_shortcut("k", Held::Command), "ctrl or cmd");
        assert!(is_shortcut("K", Held::Command), "caps lock");
        assert!(!is_shortcut("k", Held::Other), "plain k");
        assert!(!is_shortcut("k", Held::CommandAndMore), "ctrl shift k");
        assert!(!is_shortcut("j", Held::Command), "other key");
    }
}
