//! Two hats: Draft (only the text and its links) or Edit (every aid, as the writer set it).
//!
//! A layer over the lens, spelling, reading marks and cards, never a change to them. Picked in the page bar or with Ctrl+Shift+H for the session; Settings › Writing sets the
//! hat each session starts in (`EditorPrefs.hat`, per device). Demo: `?hat=draft|edit`.

use leptos::ev;
use leptos::prelude::{
    AriaAttributes, ClassAttribute, ElementChild, Get, GetUntracked, GlobalAttributes, IntoView,
    OnAttribute, Set, Signal, With, WithUntracked, component, on_cleanup, view,
    window_event_listener,
};
use wa_api::Hat;

use crate::components::Segmented;
use crate::layout::{Shell, use_shell};
use crate::state::{AppState, use_app};

/// The shortcut, as the page bar names it.
pub const SHORTCUT: &str = "Ctrl+Shift+H";

/// The hat worn: the one picked this session, else the one sessions start in.
pub const fn worn(picked: Option<Hat>, start: Hat) -> Hat {
    match picked {
        Some(hat) => hat,
        None => start,
    }
}

/// The other hat.
pub const fn other(hat: Hat) -> Hat {
    match hat {
        Hat::Draft => Hat::Edit,
        Hat::Edit => Hat::Draft,
    }
}

/// The hat worn now (tracked).
pub fn wearing(app: AppState, shell: Shell) -> Hat {
    worn(shell.hat.get(), app.settings.with(|s| s.editor.hat))
}

/// Puts the Edit hat on, so an aid the writer just turned on shows.
pub fn edit(shell: Shell) {
    shell.hat.set(Some(Hat::Edit));
}

/// Whether a key press is the hat shortcut: H with exactly Ctrl+Shift, or Cmd+Shift on a Mac.
pub const fn is_hat_key(key: &str, command_shift: bool) -> bool {
    command_shift && key.eq_ignore_ascii_case("h")
}

/// Ctrl+Shift+H (Cmd+Shift+H on a Mac) switches hats while the page is open.
pub fn shortcut(app: AppState, shell: Shell) {
    if cfg!(feature = "demo") {
        let search = crate::start::search();
        match crate::start::pairs(&search).find(|(key, _)| *key == "hat") {
            Some((_, "draft")) => shell.hat.set(Some(Hat::Draft)),
            Some((_, "edit")) => shell.hat.set(Some(Hat::Edit)),
            _ => {},
        }
    }
    let keys = window_event_listener(ev::keydown, move |event| {
        let held = (event.ctrl_key() || event.meta_key()) && event.shift_key() && !event.alt_key();
        if is_hat_key(&event.key(), held) && !event.default_prevented() {
            event.prevent_default();
            let now = worn(
                shell.hat.get_untracked(),
                app.settings.with_untracked(|s| s.editor.hat),
            );
            shell.hat.set(Some(other(now)));
        }
    });
    on_cleanup(move || keys.remove());
}

/// The Draft | Edit switch of the page bar; phones show one button with the hat worn.
#[component]
pub fn HatSwitch() -> impl IntoView {
    let app = use_app();
    let shell = use_shell();
    let hat = Signal::derive(move || wearing(app, shell));
    let name = move || match hat.get() {
        Hat::Draft => "Draft",
        Hat::Edit => "Edit",
    };
    let label = move || {
        format!(
            "{} hat. Switch to {} ({SHORTCUT})",
            name(),
            other_name(hat.get())
        )
    };
    view! {
        <span class="wa-page-hat" title=format!("Draft or Edit hat ({SHORTCUT})")>
            <Segmented
                label="Hat"
                options=vec![(Hat::Draft, "Draft"), (Hat::Edit, "Edit")]
                selected=hat
                on_select=move |chosen| shell.hat.set(Some(chosen))
            />
        </span>
        <button
            type="button"
            class="wa-chip wa-page-hat-chip"
            aria-label=label
            on:click=move |_| shell.hat.set(Some(other(hat.get_untracked())))
        >
            {name}
        </button>
    }
}

/// The name of the hat `hat` switches to.
const fn other_name(hat: Hat) -> &'static str {
    match other(hat) {
        Hat::Draft => "Draft",
        Hat::Edit => "Edit",
    }
}

#[cfg(test)]
mod tests {
    use wa_api::Hat;

    use super::{is_hat_key, other, worn};

    #[test]
    fn the_session_pick_wins_over_the_start() {
        assert_eq!(worn(None, Hat::Draft), Hat::Draft, "starts as set");
        assert_eq!(worn(Some(Hat::Edit), Hat::Draft), Hat::Edit, "picked");
        assert_eq!(worn(Some(Hat::Draft), Hat::Edit), Hat::Draft, "picked");
        assert_eq!(other(other(Hat::Draft)), Hat::Draft, "back and forth");
    }

    #[test]
    fn the_shortcut_needs_ctrl_shift() {
        assert!(is_hat_key("H", true) && is_hat_key("h", true));
        assert!(!is_hat_key("h", false) && !is_hat_key("e", true));
    }
}
