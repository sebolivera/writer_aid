//! The Tauri host: `invoke("call", { request })`, app events, the Android back button,
//! and the opener and dialog plugins when the app registers them.

use js_sys::{JSON, Reflect};
use serde::Serialize;
use serde_json::Value;
use wa_api::{ApiError, Request};
use wasm_bindgen::JsValue;
use wasm_bindgen::closure::Closure;
use wasm_bindgen::prelude::wasm_bindgen;
use wasm_bindgen_futures::spawn_local;

use super::LocalFuture;

/// What a call reports when the app answered with something that is not an `ApiError`.
const NO_ANSWER: &str = "the app did not answer this call";
/// What a reply that is not JSON reports.
const NOT_JSON: &str = "the reply was not JSON";

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_namespace = ["window", "__TAURI__", "core"], js_name = invoke, catch)]
    async fn tauri_invoke(command: &str, args: JsValue) -> Result<JsValue, JsValue>;

    #[wasm_bindgen(js_namespace = ["window", "__TAURI__", "event"], js_name = listen, catch)]
    async fn tauri_listen(event: &str, handler: &JsValue) -> Result<JsValue, JsValue>;

    #[wasm_bindgen(js_namespace = ["window", "__TAURI__", "app"], js_name = onBackButtonPress, catch)]
    async fn tauri_on_back(handler: &JsValue) -> Result<JsValue, JsValue>;

    #[wasm_bindgen(js_namespace = ["window", "__TAURI__", "app"], js_name = exit, catch)]
    async fn tauri_exit(code: i32) -> Result<JsValue, JsValue>;

    #[wasm_bindgen(js_namespace = ["window", "__TAURI__", "opener"], js_name = openUrl, catch)]
    async fn tauri_open_url(url: &str) -> Result<JsValue, JsValue>;

    #[wasm_bindgen(js_namespace = ["window", "__TAURI__", "dialog"], js_name = open, catch)]
    async fn tauri_dialog_open(options: JsValue) -> Result<JsValue, JsValue>;
}

/// The arguments of the app's single `call` command.
#[derive(Serialize)]
struct Args<'a> {
    request: &'a Request,
}

/// Sends one request to the app's `call` command.
pub fn send(request: &Request) -> LocalFuture<Result<Value, ApiError>> {
    let args = to_js(&Args { request });
    Box::pin(async move {
        let args = args.ok_or_else(|| ApiError::Invalid(NOT_JSON.to_owned()))?;
        match tauri_invoke("call", args).await {
            Ok(reply) => from_js(&reply).ok_or_else(|| ApiError::Invalid(NOT_JSON.to_owned())),
            Err(error) => Err(from_js(&error)
                .and_then(|value| serde_json::from_value(value).ok())
                .unwrap_or_else(|| ApiError::Unsupported(NO_ANSWER.to_owned()))),
        }
    })
}

/// Calls `handler` with the payload of every app event named `event`.
pub fn listen(event: &'static str, mut handler: impl FnMut(Value) + 'static) {
    let closure = Closure::<dyn FnMut(JsValue)>::new(move |message: JsValue| {
        let payload =
            Reflect::get(&message, &JsValue::from_str("payload")).unwrap_or(JsValue::NULL);
        if let Some(value) = from_js(&payload) {
            handler(value);
        }
    })
    .into_js_value();
    spawn_local(async move {
        let _unlisten: Result<JsValue, JsValue> = tauri_listen(event, &closure).await;
    });
}

/// Android: calls `handler(can_go_back)` instead of the default back action.
pub fn on_back_button(mut handler: impl FnMut(bool) + 'static) {
    if !has(&["app", "onBackButtonPress"]) {
        return;
    }
    let closure = Closure::<dyn FnMut(JsValue)>::new(move |payload: JsValue| {
        let back = Reflect::get(&payload, &JsValue::from_str("canGoBack")).unwrap_or_default();
        handler(back.as_bool().unwrap_or(false));
    })
    .into_js_value();
    spawn_local(async move {
        let _listener: Result<JsValue, JsValue> = tauri_on_back(&closure).await;
    });
}

/// Leaves the app (Android back on the last screen).
pub fn exit() {
    spawn_local(async {
        let _exited: Result<JsValue, JsValue> = tauri_exit(0).await;
    });
}

/// Opens `url` in the system browser, or in a new window without the opener plugin.
pub fn open_url(url: &str) {
    let url = url.to_owned();
    spawn_local(async move {
        if tauri_open_url(&url).await.is_err()
            && let Some(window) = web_sys::window()
        {
            let _opened = window.open_with_url_and_target(&url, "_blank");
        }
    });
}

/// Whether the app registered the dialog plugin (native folder picker).
pub fn has_folder_picker() -> bool {
    has(&["dialog", "open"])
}

/// Asks for a folder with the native picker; `None` if cancelled or unavailable.
pub fn pick_folder(title: &str) -> LocalFuture<Option<String>> {
    let options = to_js(&serde_json::json!({ "directory": true, "title": title }));
    Box::pin(async move { tauri_dialog_open(options?).await.ok()?.as_string() })
}

/// Whether `window.__TAURI__.<path…>` exists.
fn has(path: &[&str]) -> bool {
    let mut value = JsValue::from(js_sys::global());
    for key in core::iter::once(&"__TAURI__").chain(path) {
        let next = Reflect::get(&value, &JsValue::from_str(key)).unwrap_or_default();
        if next.is_undefined() || next.is_null() {
            return false;
        }
        value = next;
    }
    true
}

/// Serializable data as a JS value, through a JSON string.
fn to_js<T: Serialize>(value: &T) -> Option<JsValue> {
    let text = serde_json::to_string(value).ok()?;
    JSON::parse(&text).ok()
}

/// A JS value as JSON, through a JSON string; `undefined` becomes `null`.
fn from_js(value: &JsValue) -> Option<Value> {
    if value.is_undefined() {
        return Some(Value::Null);
    }
    let text: String = JSON::stringify(value).ok()?.into();
    serde_json::from_str(&text).ok()
}
