//! Applies the theme and the editor typeface to `<html>`: `data-theme` (read by
//! `tokens.css`), `--wa-editor-font` and `--wa-editor-size` (for the editor and previews).

use leptos::prelude::{Effect, Set, With, document, window};
use wa_api::{EditorFont, EditorPrefs, Theme};
use wasm_bindgen::closure::Closure;
use wasm_bindgen::{JsCast as _, JsValue};
use web_sys::HtmlElement;

use crate::state::AppState;

/// Keeps `<html>` in step with the settings (or `?theme=`) and the system color scheme.
pub fn follow(app: AppState) {
    watch_system(app);
    Effect::new(move |_| {
        let theme = app
            .theme_override
            .unwrap_or_else(|| app.settings.with(|s| s.theme));
        let editor = app.settings.with(|s| s.editor.clone());
        apply(theme, &editor);
    });
}

/// The CSS font stack of an editor typeface.
pub const fn font_family(font: EditorFont) -> &'static str {
    match font {
        EditorFont::Serif => "var(--wa-font-prose)",
        EditorFont::Sans => "var(--wa-font-ui)",
        EditorFont::Mono => "var(--wa-font-mono)",
    }
}

/// The `data-theme` value of a theme.
const fn theme_name(theme: Theme) -> &'static str {
    match theme {
        Theme::System => "system",
        Theme::Light => "light",
        Theme::Dark => "dark",
    }
}

fn apply(theme: Theme, editor: &EditorPrefs) {
    let Some(root) = document().document_element() else {
        return;
    };
    let _themed: Result<(), JsValue> = root.set_attribute("data-theme", theme_name(theme));
    if let Ok(root) = root.dyn_into::<HtmlElement>() {
        let style = root.style();
        let size = format!("{}px", editor.font_size);
        let _font: Result<(), JsValue> =
            style.set_property("--wa-editor-font", font_family(editor.font));
        let _size: Result<(), JsValue> = style.set_property("--wa-editor-size", &size);
    }
}

/// Follows `prefers-color-scheme: dark` into [`AppState::system_dark`].
fn watch_system(app: AppState) {
    let Ok(Some(query)) = window().match_media("(prefers-color-scheme: dark)") else {
        return;
    };
    app.system_dark.set(query.matches());
    let watched = query.clone();
    let listener =
        Closure::<dyn FnMut()>::new(move || app.system_dark.set(watched.matches())).into_js_value();
    let _listening: Result<(), JsValue> =
        query.add_event_listener_with_callback("change", listener.unchecked_ref());
}
