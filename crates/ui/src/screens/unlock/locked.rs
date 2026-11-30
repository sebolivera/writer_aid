//! The locked vault: passphrase and Unlock, or the way to the recovery words.

use leptos::ev::SubmitEvent;
use leptos::prelude::{
    AddAnyAttr, AriaAttributes, ClassAttribute, Effect, ElementChild, Get, GetUntracked, IntoView,
    OnAttribute, RwSignal, Set, Signal, Track, component, view,
};
use leptos::task::spawn_local;
use wa_api::{ApiError, UnlockVault};

use super::Step;
use crate::components::{Button, ButtonStyle, FieldKind, TextField};
use crate::state::{AppState, use_app};

/// The unlock form.
#[component]
pub fn Locked(
    /// The screen's step.
    step: RwSignal<Step>,
) -> impl IntoView {
    let app = use_app();
    let passphrase = RwSignal::new(String::new());
    let wrong = RwSignal::new(false);
    let busy = RwSignal::new(false);
    Effect::new(move |_| {
        passphrase.track();
        wrong.set(false);
    });
    let submit = move |event: SubmitEvent| {
        event.prevent_default();
        unlock(app, passphrase, wrong, busy);
    };
    let support = move || {
        wrong
            .get()
            .then(|| "That passphrase did not open the vault.".to_owned())
    };
    view! {
        <form class="wa-unlock__step" on:submit=submit aria-labelledby="wa-locked-title">
            <h2 class="wa-unlock__title" id="wa-locked-title">"Welcome back"</h2>
            <TextField
                label="Passphrase"
                value=passphrase
                kind=FieldKind::Password
                autocomplete="off"
                autofocus=true
                support=Signal::derive(support)
                error=Signal::derive(move || wrong.get())
            />
            <div class="wa-unlock__actions">
                <Button submit=true icon="lock_open" attr:disabled=move || busy.get()>
                    {move || if busy.get() { "Unlocking…" } else { "Unlock" }}
                </Button>
                <Button variant=ButtonStyle::Text on:click=move |_| step.set(Step::Recover)>
                    "Use recovery words"
                </Button>
            </div>
        </form>
    }
}

/// Tries the typed passphrase; a wrong one shows under the field.
fn unlock(
    app: AppState,
    passphrase: RwSignal<String>,
    wrong: RwSignal<bool>,
    busy: RwSignal<bool>,
) {
    let typed = passphrase.get_untracked();
    if typed.is_empty() || busy.get_untracked() {
        return;
    }
    busy.set(true);
    spawn_local(async move {
        match app.call(&UnlockVault { passphrase: typed }).await {
            Ok(()) => {
                passphrase.set(String::new());
                app.refresh_session();
            },
            Err(ApiError::BadSecret) => wrong.set(true),
            Err(error) => app.toasts.error(&error),
        }
        busy.set(false);
    });
}
