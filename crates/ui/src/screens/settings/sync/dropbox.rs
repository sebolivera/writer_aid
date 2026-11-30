//! Linking Dropbox: the writer's App key, then the code Dropbox shows; plus the short guide
//! from `docs/guides/dropbox-setup.md`.

use leptos::ev::{MouseEvent, SubmitEvent};
use leptos::prelude::{
    AddAnyAttr, ClassAttribute, ElementChild, Get, GetUntracked, IntoAny, IntoView, OnAttribute,
    RwSignal, Set, component, view,
};
use leptos::task::spawn_local;
use wa_api::{DropboxBegin, DropboxFinish};

use super::super::row::Row;
use crate::backend;
use crate::components::{Button, ButtonStyle, TextField};
use crate::state::use_app;

/// Where Dropbox apps are created.
const CONSOLE: &str = "https://www.dropbox.com/developers/apps";

/// The Dropbox row: App key, or the code step once started.
#[component]
pub fn Dropbox() -> impl IntoView {
    let started = RwSignal::new(None::<String>);
    view! {
        <Row
            title="Dropbox"
            detail="Through your own Dropbox app, limited to one folder. Dropbox sees only encrypted files."
            stack=true
        >
            {move || match started.get() {
                None => view! { <Begin started=started /> }.into_any(),
                Some(url) => view! { <Finish started=started url=url /> }.into_any(),
            }}
            <Guide />
        </Row>
    }
}

/// The App key and "Link Dropbox".
#[component]
fn Begin(started: RwSignal<Option<String>>) -> impl IntoView {
    let app = use_app();
    let key = RwSignal::new(String::new());
    let busy = RwSignal::new(false);
    let submit = move |event: SubmitEvent| {
        event.prevent_default();
        let app_key = key.get_untracked().trim().to_owned();
        if app_key.is_empty() || busy.get_untracked() {
            return;
        }
        busy.set(true);
        spawn_local(async move {
            match app.call(&DropboxBegin { app_key }).await {
                Ok(start) => started.set(Some(start.authorize_url)),
                Err(error) => app.toasts.error(&error),
            }
            busy.set(false);
        });
    };
    view! {
        <form class="wa-inline-form" on:submit=submit>
            <TextField label="App key" value=key autocomplete="off" />
            <Button submit=true variant=ButtonStyle::Tonal icon="add_link" attr:disabled=move || busy.get()>
                "Link Dropbox"
            </Button>
        </form>
    }
}

/// Open Dropbox, allow, paste the code, Finish.
#[component]
fn Finish(started: RwSignal<Option<String>>, url: String) -> impl IntoView {
    let app = use_app();
    let code = RwSignal::new(String::new());
    let busy = RwSignal::new(false);
    let submit = move |event: SubmitEvent| {
        event.prevent_default();
        let typed = code.get_untracked().trim().to_owned();
        if typed.is_empty() || busy.get_untracked() {
            return;
        }
        busy.set(true);
        spawn_local(async move {
            match app.call(&DropboxFinish { code: typed }).await {
                Ok(status) => {
                    app.sync.set(Some(status));
                    started.set(None);
                    app.toasts.show("Dropbox is linked.");
                },
                Err(error) => app.toasts.error(&error),
            }
            busy.set(false);
        });
    };
    view! {
        <form class="wa-dropbox" on:submit=submit>
            <ol class="wa-steps">
                <li>"Open Dropbox and allow access."</li>
                <li>"Paste the code Dropbox shows, then finish."</li>
            </ol>
            <Button variant=ButtonStyle::Outlined icon="ios_share" on:click=move |_| backend::open_external(&url)>
                "Open Dropbox"
            </Button>
            <div class="wa-inline-form">
                <TextField label="Code from Dropbox" value=code autocomplete="off" />
                <Button submit=true attr:disabled=move || busy.get()>"Finish"</Button>
                <Button variant=ButtonStyle::Text on:click=move |_| started.set(None)>"Cancel"</Button>
            </div>
        </form>
    }
}

/// How to make the Dropbox app and find its key.
#[component]
fn Guide() -> impl IntoView {
    let open_console = |event: MouseEvent| {
        event.prevent_default();
        backend::open_external(CONSOLE);
    };
    view! {
        <details class="wa-guide">
            <summary>"How to get an App key"</summary>
            <ol class="wa-steps">
                <li>"Open the " <a href=CONSOLE on:click=open_console>"Dropbox App Console"</a> " and choose Create app."</li>
                <li>"Pick Scoped access, then App folder, and give it a name."</li>
                <li>"Under Permissions, tick files.content.read, files.content.write and files.metadata.read, then Submit."</li>
                <li>"Under Settings, copy the App key. Writer Aid never needs the secret."</li>
            </ol>
        </details>
    }
}
