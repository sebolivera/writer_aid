//! How to make the Dropbox app, or find the key of an existing one; the short form of
//! `docs/guides/dropbox-setup.md`.

use leptos::prelude::{
    AddAnyAttr, ClassAttribute, CollectView, ElementChild, IntoView, component, view,
};
use leptos::task::spawn_local;
use wa_api::OpenDropboxConsole;

use crate::components::{Button, ButtonStyle};
use crate::platform;
use crate::state::use_app;

/// Where Dropbox apps live, to copy; `OpenDropboxConsole` opens the same page.
const CONSOLE: &str = "https://www.dropbox.com/developers/apps";

/// A web address to select or copy into a browser; never a link.
#[component]
pub fn Address(
    /// The address.
    #[prop(into)]
    url: String,
) -> impl IntoView {
    let app = use_app();
    let shown = pieces(&url);
    let copied = url;
    view! {
        <div class="wa-address">
            <code class="wa-address__text">
                {shown.into_iter().map(|piece| view! { {piece}<wbr /> }).collect_view()}
            </code>
            <Button variant=ButtonStyle::Text on:click=move |_| platform::copy_text(app, &copied)>
                "Copy address"
            </Button>
        </div>
    }
}

/// Opens the App Console through Rust; its address can also be copied.
#[component]
fn Console() -> impl IntoView {
    let app = use_app();
    let open = move |_| {
        let asked = app.call(&OpenDropboxConsole);
        spawn_local(async move {
            if asked.await.is_err() {
                app.toasts
                    .show("The browser did not open. Copy the address instead.");
            }
        });
    };
    view! {
        <Button variant=ButtonStyle::Outlined icon="ios_share" on:click=open>"Open App Console"</Button>
        <Address url=CONSOLE />
    }
}

/// `url` in pieces that may each start a line: after a `/` or `=`, and before `?` or `&`.
pub fn pieces(url: &str) -> Vec<String> {
    let mut found = vec![String::new()];
    let mut chars = url.chars().peekable();
    while let Some(ch) = chars.next() {
        if matches!(ch, '?' | '&') && found.last().is_some_and(|piece| !piece.is_empty()) {
            found.push(String::new());
        }
        if let Some(piece) = found.last_mut() {
            piece.push(ch);
        }
        if ch == '=' || (ch == '/' && chars.peek() != Some(&'/')) {
            found.push(String::new());
        }
    }
    found.retain(|piece| !piece.is_empty());
    found
}

/// How to make the Dropbox app and find its key.
#[component]
pub fn Guide() -> impl IntoView {
    view! {
        <details class="wa-guide">
            <summary>"How to get an App key"</summary>
            <Console />
            <ol class="wa-steps">
                <li>"Syncing another device already? Open your app in the console, then Settings, and copy the same App key."</li>
                <li>"Otherwise choose Create app, Scoped access, then App folder, and give it a name."</li>
                <li>"Under Permissions, tick files.content.read, files.content.write and files.metadata.read, then Submit."</li>
                <li>"Under Settings, copy the App key. Writer Aid never needs the secret."</li>
            </ol>
        </details>
    }
}

/// Where to find the key of the app that already syncs another device.
#[component]
pub fn FindKey() -> impl IntoView {
    view! {
        <details class="wa-guide">
            <summary>"Where is my App key?"</summary>
            <p class="wa-dropbox__note">
                "In the Dropbox App Console, open the app you made, then Settings."
            </p>
            <Console />
        </details>
    }
}

#[cfg(test)]
mod tests {
    use super::pieces;

    #[test]
    fn addresses_break_after_slashes_and_before_parameters() {
        let console = pieces("https://www.dropbox.com/developers/apps");
        assert_eq!(
            console,
            ["https://", "www.dropbox.com/", "developers/", "apps"]
        );
        let sign_in = pieces("https://x.com/oauth2/authorize?client_id=k&response_type=code");
        assert_eq!(
            sign_in,
            [
                "https://",
                "x.com/",
                "oauth2/",
                "authorize",
                "?client_id=",
                "k",
                "&response_type=",
                "code"
            ]
        );
        assert_eq!(
            sign_in.concat(),
            "https://x.com/oauth2/authorize?client_id=k&response_type=code"
        );
    }
}
