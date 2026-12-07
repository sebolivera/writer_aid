//! Linking Dropbox: Writer Aid's shared app (when built with one) or the writer's App key,
//! then the code Dropbox shows (shared with `screens/unlock`). Rust opens the browser; the UI never opens a web page.

use leptos::ev::{self, SubmitEvent};
use leptos::prelude::{
    AddAnyAttr, ClassAttribute, Effect, ElementChild, Get, GetUntracked, GetValue, IntoAny,
    IntoView, Memo, OnAttribute, PropAttribute, Set, SetValue, Show, Signal, StoredValue, With,
    component, document, on_cleanup, view, window_event_listener,
};
use web_sys::VisibilityState;

use super::super::row::Row;
use super::attempt::AttemptError;
use super::guide::{Address, Guide};
use crate::components::{Button, ButtonStyle, FieldKind, TextField};
use crate::platform::focus;
use crate::state::{app_key, use_app, use_linking};

/// The id of the sign-in's error (one sign-in form shows at a time).
const ERROR: &str = "wa-dropbox-error";

/// The Dropbox row of the settings.
#[component]
pub fn Dropbox() -> impl IntoView {
    let linking = use_linking();
    let detail = Signal::derive(move || {
        let words = if linking.uses_own() {
            "Through your own Dropbox app, limited to one folder. Dropbox sees only encrypted files."
        } else {
            "Writer Aid uses only its own folder in your Dropbox. Dropbox sees only encrypted files."
        };
        Some(words.to_owned())
    });
    view! {
        <Row title="Dropbox" detail=detail stack=true>
            <DropboxLink />
            <Show when=move || linking.uses_own()><Guide /></Show>
        </Row>
    }
}

/// The App key (or the shared app), or the code step while a sign-in waits, with the error
/// of the last try. Linking again keeps the app of the connection that needs it.
#[component]
pub fn DropboxLink(
    /// Whether linking is the view's main action.
    #[prop(optional, into)]
    main: Signal<bool>,
) -> impl IntoView {
    let app = use_app();
    let linking = use_linking();
    let stored = Memo::new(move |_| app.sync.with(|status| status.as_ref()?.app_key.clone()));
    Effect::new(move |_| {
        if let Some(key) = stored.get() {
            linking.follow(&key);
        }
    });
    let moved = StoredValue::new(false);
    view! {
        <div class="wa-dropbox">
            {move || {
                let entering = linking.entering.get();
                let autofocus = moved.get_value();
                moved.set_value(true);
                if entering {
                    view! { <EnterCode /> }.into_any()
                } else {
                    view! { <EnterKey main=main autofocus=autofocus /> }.into_any()
                }
            }}
        </div>
    }
}

/// "Connect Dropbox" with the shared app, or the writer's App key and "Link Dropbox"; or on
/// to the code, if a sign-in still waits.
#[component]
fn EnterKey(main: Signal<bool>, autofocus: bool) -> impl IntoView {
    let app = use_app();
    let linking = use_linking();
    let busy = linking.attempt.busy;
    let own = Memo::new(move |_| linking.uses_own());
    let submit = move |event: SubmitEvent| {
        event.prevent_default();
        linking.begin(app);
    };
    let style = move || {
        if main.get() {
            ButtonStyle::Filled
        } else {
            ButtonStyle::Tonal
        }
    };
    let form = move || {
        if own.get() {
            "wa-inline-form"
        } else {
            "wa-dropbox__actions"
        }
    };
    view! {
        <form class=form on:submit=submit>
            <Show when=move || own.get()>
                <TextField
                    label="App key"
                    value=linking.key
                    kind=FieldKind::Exact
                    autocomplete="off"
                    autofocus=autofocus
                    class="wa-dropbox__key"
                    error=Signal::derive(move || linking.refused.get())
                    described_by=Signal::derive(move || linking.attempt.error.get().map(|_why| ERROR.to_owned()))
                />
            </Show>
            {move || view! {
                <Button submit=true variant=style() icon="add_link" attr:disabled=move || busy.get()>
                    {if own.get() { "Link Dropbox" } else { "Connect Dropbox" }}
                </Button>
            }}
            <Show when=move || linking.is_waiting()>
                <Button variant=ButtonStyle::Text on:click=move |_| linking.enter_code()>"I have a code"</Button>
            </Show>
            <OtherApp />
        </form>
        <AttemptError attempt=linking.attempt id=ERROR />
    }
}

/// Switches between the shared Dropbox app and the writer's own, when this build has both.
#[component]
fn OtherApp() -> impl IntoView {
    let linking = use_linking();
    let switch = move |_| {
        let own = !linking.own.get_untracked();
        linking.change_key();
        linking.own.set(own);
        if own {
            focus::return_to(".wa-dropbox__key");
        }
    };
    let label = move || {
        if linking.own.get() {
            "Use Writer Aid's Dropbox app"
        } else {
            "Use my own Dropbox app"
        }
    };
    app_key::built_in().is_some().then(|| {
        view! {
            <Button variant=ButtonStyle::Text on:click=switch>{label}</Button>
        }
    })
}

/// Allow access in the browser, paste the code, Connect. Coming back to the app focuses
/// the code.
#[component]
fn EnterCode() -> impl IntoView {
    let app = use_app();
    let linking = use_linking();
    let busy = linking.attempt.busy;
    focus_on_return();
    let submit = move |event: SubmitEvent| {
        event.prevent_default();
        linking.finish(app);
    };
    view! {
        <form class="wa-dropbox" on:submit=submit>
            <ol class="wa-steps">
                <li>"Allow access on the Dropbox page in your browser."</li>
                <li>"Copy the code it shows, come back and paste it here."</li>
            </ol>
            <div class="wa-inline-form">
                <TextField
                    label="Code from Dropbox"
                    value=linking.code
                    kind=FieldKind::Exact
                    autocomplete="off"
                    autofocus=true
                    class="wa-dropbox__code"
                    error=Signal::derive(move || linking.refused.get())
                    described_by=Signal::derive(move || linking.attempt.error.get().map(|_why| ERROR.to_owned()))
                />
                <Button submit=true attr:disabled=move || busy.get()>
                    {move || if busy.get() { "Connecting…" } else { "Connect" }}
                </Button>
            </div>
            <AttemptError attempt=linking.attempt id=ERROR />
            <div class="wa-dropbox__more">
                <Button
                    variant=ButtonStyle::Text
                    icon="ios_share"
                    on:click=move |_| linking.begin(app)
                    attr:disabled=move || busy.get()
                >
                    "Open Dropbox again"
                </Button>
                <Button
                    variant=ButtonStyle::Text
                    on:click=move |_| linking.change_key()
                    attr:disabled=move || busy.get()
                >
                    {move || if linking.uses_own() { "Change App key" } else { "Back" }}
                </Button>
            </div>
            <p class="wa-dropbox__note">
                "Opening it again starts over: use the code from the newest page. Earlier codes stop working."
            </p>
            <details class="wa-guide" prop:open=move || linking.unopened.get()>
                <summary>"The browser did not open?"</summary>
                <p class="wa-dropbox__note">"Open this address in any browser. It keeps the current code valid:"</p>
                {move || linking.page.get().map(|url| view! { <Address url=url /> })}
            </details>
        </form>
    }
}

/// Focuses the code field whenever the writer comes back to the app.
fn focus_on_return() {
    let back = || {
        if document().visibility_state() == VisibilityState::Visible {
            focus::return_to(".wa-dropbox__code");
        }
    };
    let focused = window_event_listener(ev::focus, move |_| back());
    let shown = window_event_listener(ev::visibilitychange, move |_| back());
    on_cleanup(move || {
        focused.remove();
        shown.remove();
    });
}
