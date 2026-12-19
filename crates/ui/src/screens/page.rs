//! One page (`/page/:id`): top bar, the sheet of story-bible kinds, the editor, the details
//! (inspector on expanded windows, a bottom sheet elsewhere) and the thumb bar on phones.
//!
//! The demo build also opens `/page/demo:<key>` (see `wa_workspace::demo_page_id`),
//! `?at=<byte offset>` puts the cursor there and `?details` opens the details sheet. The page
//! screen keeps [`crate::state::AppState::current_page`] in step, which points the list pane
//! at the binder or the wiki.

pub mod bar;
pub mod changes;
pub mod details;
pub mod editor;
pub mod events;
pub mod hat;
pub mod highlights;
pub mod lastopen;
pub mod menu;
pub mod mount;
pub mod saver;
pub mod session;
pub mod sheet;
pub mod sprint;
pub mod text;
pub mod thumbs;

use std::rc::Rc;

use leptos::ev;
use leptos::html;
use leptos::prelude::{
    ClassAttribute, Effect, ElementChild, Get, GetUntracked, IntoAny, IntoView, Memo, NodeRef,
    NodeRefAttribute, OnAttribute, RwSignal, Set, Show, With, WithUntracked, component, on_cleanup,
    view, window_event_listener,
};
use leptos_router::NavigateOptions;
use leptos_router::hooks::{use_location, use_navigate, use_params_map};
use wa_domain::PageId;

use self::bar::PageBar;
use self::details::{Details, InspectorPane};
use self::editor::EditorRef;
use self::events::Go;
use self::menu::PageMenu;
use self::session::PageState;
use self::sheet::Sheet;
use self::thumbs::ThumbBar;
use crate::components::{BottomSheet, EmptyState};
use crate::layout::{Shell, use_inspector, use_shell};
use crate::state::{AppState, WindowClass, use_app};

/// The page screen.
#[component]
pub fn PageScreen() -> impl IntoView {
    let app = use_app();
    let shell = use_shell();
    let state = PageState::new();
    let node = NodeRef::<html::Div>::new();
    let scroller = NodeRef::<html::Div>::new();
    let navigate = use_navigate();
    let go: Go = Rc::new(move |path: &str| navigate(path, NavigateOptions::default()));
    let editor = mount::wire(app, shell, state, node, go);
    let info = RwSignal::new(asks_details(&crate::start::search()));
    let typing = RwSignal::new(false);
    follow_address(app, state, editor);
    focus_mode(shell);
    edit_lens(shell);
    hat::shortcut(app, shell);
    inspector(app, state, editor, scroller);
    view! {
        <PageBar state=state editor=editor info=info>
            <PageMenu state=state editor=editor />
        </PageBar>
        <div class="wa-pane__body wa-page" node_ref=scroller>
            <Show when=move || state.missing.get()>
                <EmptyState
                    icon="search"
                    title="This page is not here"
                    body="It may be in the trash, or the link is out of date."
                >
                    <a class="wa-btn wa-btn--tonal" href="/binder">"Open the binder"</a>
                </EmptyState>
            </Show>
            <Sheet state=state />
            <div
                class="wa-page__editor"
                class:wa-page__editor--gone=move || state.missing.get()
                node_ref=node
                on:focusin=move |_| typing.set(true)
                on:focusout=move |_| typing.set(false)
            ></div>
        </div>
        <Show when=move || typing.get() && (app.window.get() == WindowClass::Compact || app.keyboard.get())>
            <ThumbBar editor=editor />
        </Show>
        <Show when=move || app.window.get() != WindowClass::Expanded>
            <BottomSheet open=info title="Details">
                <Show when=move || info.get()>
                    <Details state=state editor=editor />
                </Show>
            </BottomSheet>
        </Show>
    }
}

/// Shows the details in the inspector of expanded windows, and scrolls a newly opened page
/// to its top.
fn inspector(app: AppState, state: PageState, editor: EditorRef, scroller: NodeRef<html::Div>) {
    Effect::new(move |_| {
        if state.id.get().is_some()
            && let Some(body) = scroller.get_untracked()
        {
            body.set_scroll_top(0);
        }
    });
    use_inspector(move || {
        let wide = app.window.get() == WindowClass::Expanded;
        if wide && state.id.with(Option::is_some) {
            view! { <InspectorPane state=state editor=editor /> }.into_any()
        } else {
            ().into_any()
        }
    });
}

/// Opens the page the address names, keeps the app's current page in step, and moves the
/// cursor when only `?at=` changes.
fn follow_address(app: AppState, state: PageState, editor: EditorRef) {
    let params = use_params_map();
    let location = use_location();
    Effect::new(move |_| {
        let id = params
            .with(|params| params.get("id"))
            .as_deref()
            .and_then(page_id);
        app.current_page.set(id);
        match id {
            Some(id) => state.open(app, editor, id, cursor_at(&location.search.get_untracked())),
            None => state.missing.set(true),
        }
    });
    let at = Memo::new(move |_| cursor_at(&location.search.get()));
    Effect::new(move |before: Option<Option<String>>| {
        let id = params.with_untracked(|params| params.get("id"));
        if let (Some(offset), Some(true)) = (at.get(), before.map(|before| before == id)) {
            editor.cursor_to(offset);
            editor.focus();
        }
        id
    });
}

/// Escape leaves focus mode; leaving the page ends it.
fn focus_mode(shell: Shell) {
    let keys = window_event_listener(ev::keydown, move |event| {
        if event.key() == "Escape" && shell.focus.get_untracked() {
            shell.focus.set(false);
        }
    });
    on_cleanup(move || {
        keys.remove();
        shell.focus.set(false);
    });
}

/// Ctrl+Shift+E (Cmd+Shift+E on a Mac) turns the edit lens on or off; the demo's `?lens`
/// starts with it on.
fn edit_lens(shell: Shell) {
    if cfg!(feature = "demo")
        && crate::start::pairs(&crate::start::search()).any(|(k, _)| k == "lens")
    {
        shell.lens.set(true);
    }
    let keys = window_event_listener(ev::keydown, move |event| {
        let held = (event.ctrl_key() || event.meta_key()) && event.shift_key() && !event.alt_key();
        if is_lens_key(&event.key(), held) && !event.default_prevented() {
            event.prevent_default();
            let on = !shell.lens.get_untracked();
            shell.lens.set(on);
            if on {
                hat::edit(shell);
            }
        }
    });
    on_cleanup(move || keys.remove());
}

/// Whether a key press is the edit lens shortcut: E with exactly Ctrl+Shift (`command_shift`),
/// or Cmd+Shift on a Mac.
pub const fn is_lens_key(key: &str, command_shift: bool) -> bool {
    command_shift && key.eq_ignore_ascii_case("e")
}

/// The page an address names: an id, or in the demo `demo:<key>`.
pub fn page_id(raw: &str) -> Option<PageId> {
    #[cfg(feature = "demo")]
    if let Some(key) = raw.strip_prefix("demo:") {
        return Some(wa_workspace::demo_page_id(key));
    }
    raw.parse().ok()
}

/// Whether a query string asks for the details sheet (`?details`), as a link or a shot can.
pub fn asks_details(search: &str) -> bool {
    crate::start::pairs(search).any(|(key, _value)| key == "details")
}

/// The `?at=` byte offset of a query string, if any (digits only; the rest is ignored).
pub fn cursor_at(search: &str) -> Option<u32> {
    let (_key, value) = crate::start::pairs(search).find(|(key, _value)| *key == "at")?;
    let digits: String = value.chars().take_while(char::is_ascii_digit).collect();
    digits.parse().ok()
}

#[cfg(test)]
mod tests {
    use super::{asks_details, cursor_at, is_lens_key};

    #[test]
    fn details_can_be_asked_for() {
        assert!(asks_details("?details"));
        assert!(asks_details("?details?theme=dark"));
        assert!(!asks_details("?theme=dark"));
    }

    #[test]
    fn lens_shortcut_is_ctrl_shift_e() {
        assert!(is_lens_key("E", true), "ctrl shift e");
        assert!(is_lens_key("e", true), "caps lock");
        assert!(!is_lens_key("e", false), "other modifiers");
        assert!(!is_lens_key("k", true), "another key");
    }

    #[test]
    fn at_reads_the_offset() {
        assert_eq!(cursor_at("?at=120"), Some(120), "plain");
        assert_eq!(cursor_at("?at=12?theme=dark"), Some(12), "sloppy");
        assert_eq!(cursor_at("?theme=dark&at=7"), Some(7), "later");
        assert_eq!(cursor_at("?at=x"), None, "not a number");
        assert_eq!(cursor_at(""), None, "none");
    }
}
