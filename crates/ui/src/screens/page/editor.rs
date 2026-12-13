//! The CodeMirror island (`globalThis.WaEditor`, see `editor/AGENTS.md`) bound for Rust.
//!
//! Every import catches JS exceptions, so a missing bundle leaves a blank editor instead of a
//! crash. [`EditorRef`] is a cheap `Copy` handle to the one editor of the page screen.

pub mod config;

use leptos::prelude::{LocalStorage, StoredValue, UpdateValue, WithValue};
use wasm_bindgen::JsValue;
use wasm_bindgen::closure::Closure;
use wasm_bindgen::prelude::wasm_bindgen;
use web_sys::HtmlElement;

pub use self::config::EditorConfig;

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_namespace = WaEditor, js_name = mount, catch)]
    fn wa_mount(el: &HtmlElement, config: &str, on_event: &JsValue) -> Result<u32, JsValue>;
    #[wasm_bindgen(js_namespace = WaEditor, js_name = setDoc, catch)]
    fn wa_set_doc(handle: u32, doc: &str) -> Result<(), JsValue>;
    #[wasm_bindgen(js_namespace = WaEditor, js_name = updateDoc, catch)]
    fn wa_update_doc(handle: u32, doc: &str) -> Result<(), JsValue>;
    #[wasm_bindgen(js_namespace = WaEditor, js_name = getDoc, catch)]
    fn wa_get_doc(handle: u32) -> Result<String, JsValue>;
    #[wasm_bindgen(js_namespace = WaEditor, js_name = setConfig, catch)]
    fn wa_set_config(handle: u32, partial: &str) -> Result<(), JsValue>;
    #[wasm_bindgen(js_namespace = WaEditor, js_name = setTitles, catch)]
    fn wa_set_titles(handle: u32, titles: &str) -> Result<(), JsValue>;
    #[wasm_bindgen(js_namespace = WaEditor, js_name = setMarks, catch)]
    fn wa_set_marks(handle: u32, marks: &str) -> Result<(), JsValue>;
    #[wasm_bindgen(js_namespace = WaEditor, js_name = exec, catch)]
    fn wa_exec(handle: u32, command: &str) -> Result<bool, JsValue>;
    #[wasm_bindgen(js_namespace = WaEditor, js_name = focus, catch)]
    fn wa_focus(handle: u32) -> Result<(), JsValue>;
    #[wasm_bindgen(js_namespace = WaEditor, js_name = setCursor, catch)]
    fn wa_set_cursor(handle: u32, offset: u32) -> Result<(), JsValue>;
    #[wasm_bindgen(js_namespace = WaEditor, js_name = destroy, catch)]
    fn wa_destroy(handle: u32) -> Result<(), JsValue>;
}

/// What the editor reports.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EditorEvent {
    /// The whole text, after typing pauses.
    Change(String),
    /// The cursor settled at this UTF-8 byte offset.
    Cursor(u32),
    /// The writer tapped a link pill to this page id.
    OpenLink(String),
    /// The writer picked "Create …" for this title; `[[Title]]` is already in the text.
    CreateLink(String),
    /// The writer chose "Open link" on this web or mail address.
    OpenUrl(String),
    /// The writer chose "Add to dictionary" on this word.
    AddWord(String),
}

impl EditorEvent {
    /// Reads one `onEvent(type, data)` call; `None` for an unknown type or a bad offset.
    pub fn parse(kind: &str, data: String) -> Option<Self> {
        match kind {
            "change" => Some(Self::Change(data)),
            "cursor" => data.trim().parse().ok().map(Self::Cursor),
            "open-link" => Some(Self::OpenLink(data)),
            "create-link" => Some(Self::CreateLink(data)),
            "open-url" => Some(Self::OpenUrl(data)),
            "add-word" => Some(Self::AddWord(data)),
            _ => None,
        }
    }
}

/// A mounted editor: its handle and the callback it keeps calling until destroyed.
#[derive(Debug)]
pub struct Mounted {
    handle: u32,
    _events: Closure<dyn FnMut(String, String)>,
}

/// Mounts an editor in `el`; `None` when the editor bundle is missing.
pub fn mount(
    el: &HtmlElement,
    config: &EditorConfig,
    mut on_event: impl FnMut(EditorEvent) + 'static,
) -> Option<Mounted> {
    let events = Closure::<dyn FnMut(String, String)>::new(move |kind: String, data: String| {
        if let Some(event) = EditorEvent::parse(&kind, data) {
            on_event(event);
        }
    });
    let handle = wa_mount(el, &config.json(), events.as_ref()).ok()?;
    Some(Mounted {
        handle,
        _events: events,
    })
}

/// The page screen's editor, once mounted. Calls before mounting or after destroying do nothing.
#[derive(Clone, Copy, Debug)]
pub struct EditorRef(StoredValue<Option<Mounted>, LocalStorage>);

impl EditorRef {
    /// An empty handle, owned by the calling component.
    pub fn new() -> Self {
        Self(StoredValue::new_local(None))
    }

    /// Keeps a freshly mounted editor.
    pub fn attach(self, mounted: Mounted) {
        self.0.update_value(|slot| *slot = Some(mounted));
    }

    /// The handle, if an editor is mounted.
    fn handle(self) -> Option<u32> {
        self.0
            .try_with_value(|slot| slot.as_ref().map(|m| m.handle))?
    }

    /// Whether an editor is mounted.
    pub fn is_mounted(self) -> bool {
        self.handle().is_some()
    }

    /// The full text, if an editor is mounted.
    pub fn text(self) -> Option<String> {
        wa_get_doc(self.handle()?).ok()
    }

    /// Shows `doc` with a fresh undo history; pending events of the old text are dropped.
    /// False if an editor is there but still shows something else.
    pub fn show(self, doc: &str) -> bool {
        self.handle()
            .is_none_or(|handle| wa_set_doc(handle, doc).is_ok())
    }

    /// Changes the text to `doc`, keeping the cursor and the scroll position in place;
    /// false as for [`EditorRef::show`].
    pub fn update(self, doc: &str) -> bool {
        self.handle()
            .is_none_or(|handle| wa_update_doc(handle, doc).is_ok())
    }

    /// Applies settings (theme, typeface, size, focus mode, typewriter).
    pub fn configure(self, config: &EditorConfig) {
        if let Some(handle) = self.handle() {
            let _set: Result<(), JsValue> = wa_set_config(handle, &config.json());
        }
    }

    /// Replaces the pages offered for links, as a JSON array of title entries.
    pub fn titles(self, json: &str) {
        if let Some(handle) = self.handle() {
            let _set: Result<(), JsValue> = wa_set_titles(handle, json);
        }
    }

    /// Highlights reading marks, a JSON array of `MarkSpan` (UTF-8 byte offsets of the text).
    pub fn marks(self, json: &str) {
        if let Some(handle) = self.handle() {
            let _set: Result<(), JsValue> = wa_set_marks(handle, json);
        }
    }

    /// Runs a thumb-bar command such as `undo` or `emDash`.
    pub fn exec(self, command: &str) {
        if let Some(handle) = self.handle() {
            let _ran: Result<bool, JsValue> = wa_exec(handle, command);
        }
    }

    /// Focuses the text (on phones this opens the keyboard).
    pub fn focus(self) {
        if let Some(handle) = self.handle() {
            let _focused: Result<(), JsValue> = wa_focus(handle);
        }
    }

    /// Puts the cursor at a UTF-8 byte offset, scrolled into view.
    pub fn cursor_to(self, offset: u32) {
        if let Some(handle) = self.handle() {
            let _moved: Result<(), JsValue> = wa_set_cursor(handle, offset);
        }
    }

    /// Removes the editor and drops its callback.
    pub fn destroy(self) {
        let mounted = self.0.try_update_value(Option::take).flatten();
        if let Some(mounted) = mounted {
            let _gone: Result<(), JsValue> = wa_destroy(mounted.handle);
        }
    }
}

impl Default for EditorRef {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::EditorEvent;

    #[test]
    fn events_parse() {
        let parse = |kind: &str, data: &str| EditorEvent::parse(kind, data.to_owned());
        assert_eq!(
            parse("change", "Hi"),
            Some(EditorEvent::Change("Hi".to_owned())),
            "change"
        );
        assert_eq!(
            parse("cursor", "42"),
            Some(EditorEvent::Cursor(42)),
            "cursor"
        );
        assert_eq!(parse("cursor", "-1"), None, "negative offset");
        assert_eq!(
            parse("open-link", "abc"),
            Some(EditorEvent::OpenLink("abc".to_owned())),
            "open"
        );
        assert_eq!(
            parse("open-url", "https://example.org"),
            Some(EditorEvent::OpenUrl("https://example.org".to_owned())),
            "web link"
        );
        assert_eq!(
            parse("add-word", "Iris"),
            Some(EditorEvent::AddWord("Iris".to_owned())),
            "dictionary"
        );
        assert_eq!(parse("blink", ""), None, "unknown");
    }
}
