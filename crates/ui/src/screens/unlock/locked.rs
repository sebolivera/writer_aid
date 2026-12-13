//! The locked vault: passphrase and Unlock, the fingerprint when it is on (Android), the
//! way to the recovery words, and forgetting a vault that is not this writer's to open.

use leptos::ev::SubmitEvent;
use leptos::prelude::{
    AddAnyAttr, AriaAttributes, ClassAttribute, Effect, ElementChild, Get, GetUntracked,
    GlobalAttributes, IntoView, OnAttribute, RwSignal, Set, Show, Signal, Track, With, component,
    view,
};
use leptos::task::spawn_local;
use wa_api::{ApiError, BiometricOutcome, GetBiometrics, UnlockBiometrics, UnlockVault};

use super::flow::{Flow, Step};
use crate::components::{Button, ButtonStyle, FieldKind, TextField};
use crate::platform::focus;
use crate::screens::settings::forget::ForgetDialog;
use crate::state::{AppState, use_app};

/// The unlock form.
#[component]
pub fn Locked(
    /// The screen's state.
    flow: Flow,
) -> impl IntoView {
    let app = use_app();
    let (step, joined) = (flow.step, flow.joined);
    let passphrase = RwSignal::new(String::new());
    let wrong = RwSignal::new(false);
    let busy = RwSignal::new(false);
    let (finger, note) = offer_fingerprint(app);
    clear_when_typing(passphrase, wrong);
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
            <h2 class="wa-unlock__title" id="wa-locked-title" tabindex="-1">
                {move || if joined.get() { "Vault found" } else { "Welcome back" }}
            </h2>
            <Show when=move || joined.get()>
                <p class="wa-unlock__text">"Enter the passphrase from your other device."</p>
            </Show>
            <TextField
                label="Passphrase"
                value=passphrase
                kind=FieldKind::Password
                autocomplete="off"
                autofocus=true
                support=Signal::derive(support)
                error=Signal::derive(move || wrong.get())
            />
            {move || note.get().map(|text| view! { <p class="wa-unlock__text">{text}</p> })}
            <RekeyedNote />
            <HeldNote />
            <div class="wa-unlock__actions">
                <FingerprintButton finger=finger note=note />
                <Button submit=true icon="lock_open" attr:disabled=move || busy.get()>
                    {move || if busy.get() { "Unlocking…" } else { "Unlock" }}
                </Button>
                <Button variant=ButtonStyle::Text on:click=move |_| step.set(Step::Recover)>
                    "Use recovery words"
                </Button>
            </div>
            <LeaveVault />
        </form>
    }
}

/// "Not this vault? Forget it on this device…": the Settings forget flow, without unlocking.
/// `?forget` opens it at start (for screenshots).
#[component]
fn LeaveVault() -> impl IntoView {
    let search = crate::start::search();
    let open = RwSignal::new(crate::start::pairs(&search).any(|(key, _)| key == "forget"));
    view! {
        <div class="wa-unlock__leave">
            <Button variant=ButtonStyle::Text on:click=move |_| open.set(true)>
                "Not this vault? Forget it on this device…"
            </Button>
        </div>
        <ForgetDialog open=open />
    }
}

/// Takes back "wrong passphrase" as soon as the writer types again.
fn clear_when_typing(passphrase: RwSignal<String>, wrong: RwSignal<bool>) {
    Effect::new(move |_| {
        passphrase.track();
        wrong.set(false);
    });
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
            Err(ApiError::BadSecret) => {
                wrong.set(true);
                focus::first_invalid();
            },
            Err(error) => app.toasts.error(&error),
        }
        busy.set(false);
    });
}

/// Says that another device re-keyed the vault: the new passphrase opens it now (ADR 0020).
#[component]
fn RekeyedNote() -> impl IntoView {
    let app = use_app();
    move || {
        let when = app.session.with(|status| status.as_ref()?.rekeyed)?;
        let ago = crate::clock::ago(crate::clock::now(), when);
        Some(view! {
            <p class="wa-unlock__text" role="status">
                {format!(
                    "This vault was re-keyed on another device {ago}. The new passphrase follows it; \
                     the old one still opens this copy. What this device never sent comes along as copies."
                )}
            </p>
        })
    }
}

/// Says that text shared from another app waits, in memory only, for the unlock.
#[component]
fn HeldNote() -> impl IntoView {
    let shared = crate::shared::use_held();
    move || {
        let held = shared.0.get();
        (held > 0).then(|| {
            let text = if held == 1 {
                "Shared text waits in memory only: unlock to add it to the Inbox. Closing the app first loses it."
            } else {
                "Shared texts wait in memory only: unlock to add them to the Inbox. Closing the app first loses them."
            };
            view! {
                <p class="wa-unlock__text" role="status">
                    {text}
                </p>
            }
        })
    }
}

/// "Use fingerprint", while fingerprint unlock is on.
#[component]
fn FingerprintButton(
    finger: RwSignal<bool>,
    note: RwSignal<Option<&'static str>>,
) -> impl IntoView {
    let app = use_app();
    view! {
        <Show when=move || finger.get()>
            <Button variant=ButtonStyle::Tonal icon="lock_open" on:click=move |_| fingerprint(app, finger, note)>
                "Use fingerprint"
            </Button>
        </Show>
    }
}

/// Whether to show the fingerprint button, and a note under the field. When fingerprint
/// unlock is on, the button shows and the prompt opens at once.
fn offer_fingerprint(app: AppState) -> (RwSignal<bool>, RwSignal<Option<&'static str>>) {
    let finger = RwSignal::new(false);
    let note = RwSignal::new(None::<&'static str>);
    spawn_local(async move {
        if app
            .call(&GetBiometrics)
            .await
            .is_ok_and(|found| found.enabled)
        {
            finger.set(true);
            fingerprint(app, finger, note);
        }
    });
    (finger, note)
}

/// Asks for the fingerprint; whatever goes wrong, the passphrase field stays.
fn fingerprint(app: AppState, finger: RwSignal<bool>, note: RwSignal<Option<&'static str>>) {
    spawn_local(async move {
        match app.call(&UnlockBiometrics).await {
            Ok(BiometricOutcome::Done) => app.refresh_session(),
            Ok(BiometricOutcome::Cancelled) => {},
            Ok(BiometricOutcome::Unavailable) => note.set(Some(
                "Fingerprint unlock is not available right now. Use your passphrase.",
            )),
            Ok(BiometricOutcome::Retired) => {
                finger.set(false);
                note.set(Some(
                    "Fingerprint unlock was turned off because the passphrase or your fingerprints changed. Unlock with your passphrase, then turn it on again in Settings.",
                ));
            },
            Err(error) => app.toasts.error(&error),
        }
    });
}
