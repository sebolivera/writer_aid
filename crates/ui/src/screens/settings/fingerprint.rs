//! Fingerprint unlock and quick lock (Android; hidden where the app answers `available: false`).
//!
//! Turning it on asks for the passphrase again, then for a fingerprint.

use leptos::prelude::{
    AddAnyAttr, ClassAttribute, ElementChild, Get, GetUntracked, IntoView, RwSignal, Set, Show,
    Signal, With, component, view,
};
use leptos::task::spawn_local;
use wa_api::{
    ApiError, BiometricOutcome, Biometrics, DisableBiometrics, EnableBiometrics, GetBiometrics,
};

use super::row::SwitchRow;
use crate::components::{Button, ButtonStyle, Dialog, FieldKind, TextField};
use crate::state::{AppState, use_app};

/// The fingerprint switch, and "Lock sooner" once it is on.
#[component]
pub fn FingerprintRows() -> impl IntoView {
    let app = use_app();
    let status = RwSignal::new(Biometrics::default());
    let asking = RwSignal::new(false);
    refresh(app, status);
    let toggle = move |on: bool| {
        if on {
            asking.set(true);
        } else {
            turn_off(app, status);
        }
    };
    let quick_shown = move || status.get().enabled || app.settings.with(|s| s.quick_lock);
    view! {
        <Show when=move || status.get().available>
            <SwitchRow
                title="Unlock with fingerprint"
                detail="Your passphrase always works too. This turns itself off when the passphrase or your fingerprints change."
                checked=Signal::derive(move || status.get().enabled)
                on_toggle=toggle
            />
        </Show>
        <Show when=quick_shown>
            <SwitchRow
                title="Lock sooner"
                detail="Locks after 30 seconds without a tap, and as soon as you leave the app."
                checked=Signal::derive(move || app.settings.with(|s| s.quick_lock))
                on_toggle=move |on| app.edit_settings(|s| s.quick_lock = on)
            />
        </Show>
        <EnableDialog open=asking status=status />
    }
}

/// Asks for the passphrase, then the app shows the fingerprint prompt.
#[component]
fn EnableDialog(open: RwSignal<bool>, status: RwSignal<Biometrics>) -> impl IntoView {
    let app = use_app();
    let passphrase = RwSignal::new(String::new());
    let wrong = RwSignal::new(false);
    let busy = RwSignal::new(false);
    let submit = move |_| {
        let typed = passphrase.get_untracked();
        if typed.is_empty() || busy.get_untracked() {
            return;
        }
        busy.set(true);
        wrong.set(false);
        spawn_local(async move {
            match app.call(&EnableBiometrics { passphrase: typed }).await {
                Ok(outcome) => {
                    passphrase.set(String::new());
                    open.set(false);
                    say(app, outcome);
                },
                Err(ApiError::BadSecret) => wrong.set(true),
                Err(error) => app.toasts.error(&error),
            }
            busy.set(false);
            refresh(app, status);
        });
    };
    let support = move || {
        wrong
            .get()
            .then(|| "That is not the vault's passphrase.".to_owned())
    };
    view! {
        <Dialog open=open headline="Unlock with fingerprint" icon="lock_open">
            <p class="wa-dialog__body">
                "Type your passphrase to confirm. Then touch the sensor: your fingerprint will unlock this vault on this phone only."
            </p>
            <TextField
                label="Passphrase"
                value=passphrase
                kind=FieldKind::Password
                autocomplete="off"
                support=Signal::derive(support)
                error=Signal::derive(move || wrong.get())
            />
            <div class="wa-dialog__actions">
                <Button variant=ButtonStyle::Text on:click=move |_| open.set(false)>"Cancel"</Button>
                <Button variant=ButtonStyle::Text attr:disabled=move || busy.get() on:click=submit>"Turn on"</Button>
            </div>
        </Dialog>
    }
}

/// Plain words for how turning it on ended.
fn say(app: AppState, outcome: BiometricOutcome) {
    match outcome {
        BiometricOutcome::Done => app.toasts.show("Fingerprint unlock is on."),
        BiometricOutcome::Cancelled => {},
        BiometricOutcome::Unavailable | BiometricOutcome::Retired => app
            .toasts
            .show("Fingerprint unlock could not be turned on. Try again later."),
    }
}

/// Asks the app whether fingerprint unlock is available and on.
fn refresh(app: AppState, status: RwSignal<Biometrics>) {
    spawn_local(async move {
        if let Ok(found) = app.call(&GetBiometrics).await {
            status.set(found);
        }
    });
}

fn turn_off(app: AppState, status: RwSignal<Biometrics>) {
    spawn_local(async move {
        match app.call(&DisableBiometrics).await {
            Ok(()) => app.toasts.show("Fingerprint unlock is off."),
            Err(error) => app.toasts.error(&error),
        }
        refresh(app, status);
    });
}
