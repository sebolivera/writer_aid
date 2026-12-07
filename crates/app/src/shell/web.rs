//! What the WebView may load (only the app itself), and the pages Rust opens in the
//! system browser: the Dropbox sign-in and the Dropbox App Console.

use serde_json::Value;
use tauri::webview::NewWindowResponse;
use tauri::{AppHandle, Url, WebviewWindowBuilder};
use tauri_plugin_opener::OpenerExt as _;
use wa_api::{ApiError, DropboxStart};

/// Where the writer makes the Dropbox app. Fixed: the UI cannot choose a page to open.
const CONSOLE: &str = "https://www.dropbox.com/developers/apps";

/// Opens the configured windows. They may only show the app, and open no other window.
///
/// `tauri.conf.json` sets `create: false`, so no window exists without these handlers.
/// Android has no new-window hook: its WebView has multiple windows off, so a new window
/// would load in this one, where the navigation check refuses it.
pub(super) fn open_windows(app: &tauri::App) -> tauri::Result<()> {
    for config in &app.config().app.windows {
        WebviewWindowBuilder::from_config(app, config)?
            .on_navigation(|url| {
                let allowed = is_app(url);
                if !allowed {
                    log::warn!("a page outside the app was blocked");
                }
                allowed
            })
            .on_new_window(|_url, _features| NewWindowResponse::Deny)
            .build()?;
    }
    Ok(())
}

/// Whether `url` is the app itself: Tauri's own origin (`tauri://localhost`, on Android
/// and Windows `http://tauri.localhost`), or the dev server in debug builds.
fn is_app(url: &Url) -> bool {
    let own = match url.scheme() {
        "tauri" => url.host_str() == Some("localhost") && url.port().is_none(),
        "http" | "https" => url.host_str() == Some("tauri.localhost") && url.port().is_none(),
        _ => false,
    };
    let dev = cfg!(debug_assertions)
        && url.scheme() == "http"
        && url.host_str() == Some("localhost")
        && url.port() == Some(1420);
    (own || dev) && url.username().is_empty() && url.password().is_none()
}

/// Opens the page of a `sync.dropbox_begin` reply in the browser.
///
/// If that fails the sign-in goes on waiting, and `sync.dropbox_pending` answers its page.
pub(super) fn open_sign_in(app: &AppHandle, reply: &Value) -> Result<(), ApiError> {
    let start = serde_json::from_value::<DropboxStart>(reply.clone())
        .map_err(|err| ApiError::Invalid(err.to_string()))?;
    open(app, &start.authorize_url)
}

/// Opens the Dropbox App Console in the browser.
pub(super) fn open_console(app: &AppHandle) -> Result<(), ApiError> {
    open(app, CONSOLE)
}

/// Opens a Dropbox page in the system browser, never in the app.
fn open(app: &AppHandle, url: &str) -> Result<(), ApiError> {
    app.opener().open_url(url, None::<&str>).map_err(|_err| {
        log::warn!("the browser could not be opened");
        let why = "the browser could not be opened. Copy the link and open it yourself";
        ApiError::Unsupported(why.to_owned())
    })
}

#[cfg(test)]
mod tests {
    use tauri::Url;

    use super::{CONSOLE, is_app};

    #[test]
    fn only_the_app_itself_may_load() {
        let allowed = |url: &str| is_app(&Url::parse(url).unwrap());
        for url in [
            "tauri://localhost",
            "tauri://localhost/index.html",
            "http://tauri.localhost/",
            "https://tauri.localhost/page",
        ] {
            assert!(allowed(url), "{url}");
        }
        for url in [
            CONSOLE,
            "https://www.dropbox.com/oauth2/authorize?client_id=x",
            "https://tauri.localhost.example.com/",
            "https://tauri.localhost@example.com/",
            "https://user@tauri.localhost/",
            "http://tauri.localhost:8080/",
            "tauri://example.com/",
            "http://localhost:1421/",
            "file:///etc/passwd",
            "data:text/html,x",
            "javascript:alert(1)",
            "about:blank",
            "blob:https://example.com/x",
        ] {
            assert!(!allowed(url), "{url}");
        }
        let dev = "http://localhost:1420/";
        assert_eq!(allowed(dev), cfg!(debug_assertions), "debug builds only");
    }
}
