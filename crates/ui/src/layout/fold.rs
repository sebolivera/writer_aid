//! The Details panel of wide windows folds to a thin strip: by its button, the strip's
//! button, or Ctrl+Shift+D. The choice is kept per device in `Settings.layout`.

use leptos::ev;
use leptos::prelude::{
    AriaAttributes, ClassAttribute, ElementChild, GetUntracked, GlobalAttributes, IntoView,
    OnAttribute, Update, WithUntracked, component, on_cleanup, view, window_event_listener,
};

use super::Shell;
use super::panes::keep;
use crate::components::Icon;
use crate::state::{AppState, WindowClass, use_app};

/// Folds or unfolds the Details panel and stores the choice.
pub fn toggle_details(app: AppState, shell: Shell) {
    shell
        .sizes
        .update(|layout| layout.details_folded = !layout.details_folded);
    keep(app, shell);
}

/// Ctrl+Shift+D (Cmd+Shift+D on a Mac) folds or unfolds the Details panel of wide windows.
pub fn details_shortcut(app: AppState, shell: Shell) {
    let keys = window_event_listener(ev::keydown, move |event| {
        let held = (event.ctrl_key() || event.meta_key()) && event.shift_key() && !event.alt_key();
        let shown = shell.inspector.with_untracked(Option::is_some)
            && app.window.get_untracked() == WindowClass::Expanded;
        if is_details_key(&event.key(), held) && shown && !event.default_prevented() {
            event.prevent_default();
            toggle_details(app, shell);
        }
    });
    on_cleanup(move || keys.remove());
}

/// Whether a key press is the Details shortcut: D with Ctrl+Shift, or Cmd+Shift on a Mac.
pub const fn is_details_key(key: &str, command_shift: bool) -> bool {
    command_shift && key.eq_ignore_ascii_case("d")
}

/// The thin strip a folded Details panel leaves: one button unfolds it.
#[component]
pub fn FoldedStrip(
    /// The shell it belongs to.
    shell: Shell,
) -> impl IntoView {
    let app = use_app();
    view! {
        <div class="wa-app__strip">
            <button
                type="button"
                class="wa-icon-btn wa-app__unfold"
                aria-label="Show details (Ctrl+Shift+D)"
                title="Show details (Ctrl+Shift+D)"
                aria-expanded="false"
                on:click=move |_| toggle_details(app, shell)
            >
                <Icon name="chevron_right" />
            </button>
            <span class="wa-app__strip-label" aria-hidden="true">"Details"</span>
        </div>
    }
}

/// The button in the Details panel's top bar that folds it.
#[component]
pub fn FoldButton() -> impl IntoView {
    let app = use_app();
    let shell = super::use_shell();
    view! {
        <button
            type="button"
            class="wa-icon-btn wa-app__fold"
            aria-label="Hide details (Ctrl+Shift+D)"
            title="Hide details (Ctrl+Shift+D)"
            aria-expanded="true"
            on:click=move |_| toggle_details(app, shell)
        >
            <Icon name="chevron_right" />
        </button>
    }
}

#[cfg(test)]
mod tests {
    use super::is_details_key;

    #[test]
    fn details_shortcut_is_ctrl_shift_d() {
        assert!(is_details_key("D", true), "ctrl shift d");
        assert!(is_details_key("d", true), "caps lock");
        assert!(!is_details_key("d", false), "other modifiers");
        assert!(!is_details_key("e", true), "the lens key");
    }
}
