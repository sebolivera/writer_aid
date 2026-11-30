//! Quick capture (`/capture`): one box, saved to the inbox. Reached in one tap from the FAB.

use leptos::ev::SubmitEvent;
use leptos::prelude::{
    AddAnyAttr, ClassAttribute, ElementChild, Get, GetUntracked, IntoView, OnAttribute, RwSignal,
    Set, component, view, window,
};
use leptos::task::spawn_local;
use leptos_router::hooks::use_navigate;
use wa_api::Capture;

use super::PaneBody;
use crate::components::{Button, FieldKind, TextField, TopBar};
use crate::state::use_app;

/// The capture screen. After saving it returns to where the writer came from.
#[component]
pub fn CaptureScreen() -> impl IntoView {
    let app = use_app();
    let text = RwSignal::new(String::new());
    let busy = RwSignal::new(false);
    let navigate = use_navigate();
    let save = move |event: SubmitEvent| {
        event.prevent_default();
        let captured = text.get_untracked();
        if captured.trim().is_empty() || busy.get_untracked() {
            return;
        }
        busy.set(true);
        let navigate = navigate.clone();
        spawn_local(async move {
            match app.call(&Capture { text: captured }).await {
                Ok(_page) => {
                    text.set(String::new());
                    app.toasts.show("Saved to the inbox");
                    app.refresh_inbox();
                    leave(&navigate);
                },
                Err(error) => app.toasts.error(&error),
            }
            busy.set(false);
        });
    };
    view! {
        <TopBar title="Capture" back="/" />
        <PaneBody class="wa-capture">
            <form class="wa-capture__form" on:submit=save>
                <TextField
                    label="A line, an idea, a name"
                    value=text
                    kind=FieldKind::Multiline
                    support="The first line becomes its title."
                    autofocus=true
                />
                <Button submit=true icon="inbox" attr:disabled=move || busy.get()>"Save to inbox"</Button>
            </form>
        </PaneBody>
    }
}

/// Goes back a step, or to the desk when the capture screen was the first one opened.
fn leave(navigate: &impl Fn(&str, leptos_router::NavigateOptions)) {
    let history = window().history().ok();
    match history.filter(|history| history.length().is_ok_and(|length| length > 1)) {
        Some(history) => {
            let _back: Result<(), wasm_bindgen::JsValue> = history.back();
        },
        None => navigate("/", leptos_router::NavigateOptions::default()),
    }
}
