//! What the WebView may load (only the app itself), and the pages Rust opens in the
//! system browser: the Dropbox sign-in, the Dropbox App Console and links the writer opens.

use serde_json::Value;
use tauri::webview::NewWindowResponse;
use tauri::{AppHandle, Url, WebviewWindowBuilder};
use tauri_plugin_opener::OpenerExt as _;
use wa_api::{ApiError, Call as _, DropboxStart, OpenDropboxConsole, OpenLink, Request};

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

/// Answers the calls that open a page: `sync.dropbox_console` and `link.open`.
pub(super) fn answer(app: &AppHandle, request: &Request) -> Result<Option<Value>, ApiError> {
    match request.name.as_str() {
        OpenDropboxConsole::NAME => {
            open(app, CONSOLE)?;
            wa_api::encode_reply::<OpenDropboxConsole>(&()).map(Some)
        },
        OpenLink::NAME => {
            let call = wa_api::decode_args::<OpenLink>(request)?;
            let url = openable(&call.url)
                .ok_or_else(|| ApiError::Invalid("only web and mail links open".to_owned()))?;
            open(app, url.as_str())?;
            wa_api::encode_reply::<OpenLink>(&()).map(Some)
        },
        _ => Ok(None),
    }
}

/// `url` if the system may open it: `http`/`https` with a host and no user name, or
/// `mailto` with only its address (a query could ask the mail app to attach a file).
/// Never `file:`, `javascript:`, `data:` or the app's own pages.
fn openable(url: &str) -> Option<Url> {
    let mut url = Url::parse(url.trim()).ok()?;
    if url.scheme() == "mailto" {
        url.set_query(None);
        url.set_fragment(None);
        return Some(url);
    }
    let web = matches!(url.scheme(), "http" | "https")
        && url.host_str().is_some_and(|host| !host.is_empty())
        && url.username().is_empty()
        && url.password().is_none()
        && !is_app(&url);
    web.then_some(url)
}

/// Opens a page in the system browser, never in the app.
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

    use super::{CONSOLE, is_app, openable};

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

    #[test]
    fn links_open_only_on_the_web_or_in_mail() {
        for url in [
            "https://example.org/map",
            " http://a.b/c ",
            "mailto:me@example.org",
        ] {
            assert!(openable(url).is_some(), "{url}");
        }
        for url in [
            "file:///etc/passwd",
            "javascript:alert(1)",
            "data:text/html,x",
            "tauri://localhost/page",
            "https://tauri.localhost/page",
            "https://bank.example@evil.example/",
            "www.example.org",
            "about:blank",
        ] {
            assert!(openable(url).is_none(), "{url}");
        }
    }

    #[test]
    fn mail_links_never_carry_attachments() {
        for url in [
            "mailto:me@example.org?attach=/home/me/.ssh/id_ed25519",
            "mailto:me@example.org?subject=Hi&ATTACHMENT=file:///etc/passwd",
            "mailto:me@example.org?Attach=x#frag",
        ] {
            let opened = openable(url).unwrap();
            assert_eq!(opened.as_str(), "mailto:me@example.org", "{url}");
        }
    }
}
