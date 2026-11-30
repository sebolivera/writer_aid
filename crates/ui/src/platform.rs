//! Platform glue: the window width class, the on-screen keyboard, and in the app (not the
//! demo) the Tauri `session` and `sync` events and the Android back button.

pub mod keyboard;

use leptos::ev;
use leptos::prelude::{Set, window, window_event_listener};
use leptos::task::spawn_local;
use wasm_bindgen_futures::JsFuture;

use crate::state::{AppState, WindowClass};

/// Starts watching the window and, in the app, the Tauri events.
pub fn start(app: AppState) {
    app.window.set(window_class());
    let _resize = window_event_listener(ev::resize, move |_| app.window.set(window_class()));
    keyboard::watch(app);
    #[cfg(not(feature = "demo"))]
    tauri_glue(app);
}

/// Whether this is the Android app (no folder sync or folder export there).
pub fn is_android() -> bool {
    window()
        .navigator()
        .user_agent()
        .is_ok_and(|agent| agent.contains("Android"))
}

/// Puts `text` on the clipboard and says how that went.
pub fn copy_text(app: AppState, text: &str) {
    let written = window().navigator().clipboard().write_text(text);
    spawn_local(async move {
        match JsFuture::from(written).await {
            Ok(_done) => app.toasts.show("Copied."),
            Err(_refused) => app
                .toasts
                .show("Could not copy. Select the text and copy it by hand."),
        }
    });
}

/// The width class of the window, matching the breakpoints of `layout.css`.
fn window_class() -> WindowClass {
    let width = window()
        .inner_width()
        .ok()
        .and_then(|width| width.as_f64())
        .unwrap_or(0.0);
    if width >= 1024.0 {
        WindowClass::Expanded
    } else if width >= 600.0 {
        WindowClass::Medium
    } else {
        WindowClass::Compact
    }
}

/// App events update the state; the back button closes overlays, goes back, or exits.
#[cfg(not(feature = "demo"))]
fn tauri_glue(app: AppState) {
    use wa_api::{SessionStatus, SyncStatus};

    use crate::backend::tauri;

    tauri::listen("session", move |payload| {
        if let Ok(status) = serde_json::from_value::<SessionStatus>(payload) {
            app.sync.set(status.sync.clone());
            app.session.set(Some(status));
        }
    });
    tauri::listen("sync", move |payload| {
        if let Ok(status) = serde_json::from_value::<SyncStatus>(payload) {
            app.sync.set(Some(status));
        }
    });
    tauri::on_back_button(move |can_go_back| {
        if app.overlays.close_top() {
            return;
        }
        match window().history() {
            Ok(history) if can_go_back => {
                let _back: Result<(), wasm_bindgen::JsValue> = history.back();
            },
            Ok(_) | Err(_) => tauri::exit(),
        }
    });
}
