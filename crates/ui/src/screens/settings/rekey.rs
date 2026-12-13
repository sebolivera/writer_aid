//! Settings › Security › Change passphrase (ADR 0020): the new passphrase, then, for a
//! re-key, the other devices locked, the copy with its progress, and the new words.
//!
//! One dialog walks the steps. `?rekey=form|lock|copying|stopped|words|confirm` opens it at
//! a step in the demo.

use leptos::prelude::{
    AddAnyAttr, ClassAttribute, ElementChild, Get, GetUntracked, GlobalAttributes, IntoAny,
    IntoView, OnAttribute, PropAttribute, RwSignal, Set, Show, Signal, component,
    event_target_checked, view,
};
use wa_api::{ApiError, ChangePassphrase, DeviceList, RekeyStatus};
use wa_domain::DeviceId;

use super::rekey_lock::{Copying, Lock, Resume};
use super::rekey_words::{Confirm, NewWords};
use crate::components::{Button, ButtonStyle, Dialog, FieldKind, TextField};
use crate::screens::unlock::create::{NewPassphrase, Pair};
use crate::state::attempt::reason;
use crate::state::use_app;

/// Where the dialog stands.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Stage {
    /// The current passphrase and the new one.
    #[default]
    Form,
    /// The other devices are asked to lock (re-key).
    Lock,
    /// The new vault is sent.
    Copying,
    /// The re-key stopped: resume or cancel.
    Resume,
    /// The new recovery words.
    Words,
    /// Three of them typed back.
    Confirm,
}

/// The dialog's state, shared by its steps.
#[derive(Clone, Copy, Debug)]
pub struct Flow {
    /// The dialog is open.
    pub open: RwSignal<bool>,
    /// Its step.
    pub stage: RwSignal<Stage>,
    /// The last re-key status.
    pub status: RwSignal<RekeyStatus>,
    /// The current passphrase, until the re-key starts.
    pub current: RwSignal<String>,
    /// The new passphrase, twice; kept until the re-key ends, to resume it.
    pub pair: Pair,
    /// The writer asked for a re-key.
    pub rekey: RwSignal<bool>,
    /// Why the last step failed.
    pub error: RwSignal<Option<String>>,
    /// The devices, with their answers to the lock request.
    pub devices: RwSignal<DeviceList>,
    /// The devices the writer chose to go without.
    pub gone: RwSignal<Vec<DeviceId>>,
}

impl Flow {
    /// A closed dialog.
    pub fn new(status: RwSignal<RekeyStatus>) -> Self {
        Self {
            open: RwSignal::new(false),
            stage: RwSignal::new(Stage::Form),
            status,
            current: RwSignal::new(String::new()),
            pair: Pair::default(),
            rekey: RwSignal::new(false),
            error: RwSignal::new(None),
            devices: RwSignal::new(DeviceList::default()),
            gone: RwSignal::new(Vec::new()),
        }
    }

    /// Opens the dialog at `stage`.
    pub fn show(self, stage: Stage) {
        self.error.set(None);
        self.stage.set(stage);
        self.open.set(true);
    }

    /// Closes the dialog and forgets every passphrase typed.
    pub fn close(self) {
        self.open.set(false);
        self.current.set(String::new());
        self.pair.clear();
        self.pair.tried.set(false);
    }
}

/// The dialog, at the step its [`Flow`] is on.
#[component]
pub fn RekeyDialog(
    /// The dialog's state.
    flow: Flow,
) -> impl IntoView {
    let headline = move || match flow.stage.get() {
        Stage::Form => "Change passphrase",
        Stage::Lock => "Lock the other devices",
        Stage::Copying => "Re-keying your vault",
        Stage::Resume => "The re-key stopped",
        Stage::Words => "Your new recovery words",
        Stage::Confirm => "Check your new words",
    };
    let body = move || match flow.stage.get() {
        Stage::Form => view! { <Form flow=flow /> }.into_any(),
        Stage::Lock => view! { <Lock flow=flow /> }.into_any(),
        Stage::Copying => view! { <Copying flow=flow /> }.into_any(),
        Stage::Resume => view! { <Resume flow=flow /> }.into_any(),
        Stage::Words => view! { <NewWords flow=flow /> }.into_any(),
        Stage::Confirm => view! { <Confirm flow=flow /> }.into_any(),
    };
    view! {
        <Dialog open=flow.open headline=Signal::derive(headline) icon="lock">
            {body}
        </Dialog>
    }
}

/// The current passphrase, the new one twice, and whether to re-key.
#[component]
fn Form(flow: Flow) -> impl IntoView {
    let app = use_app();
    let busy = RwSignal::new(false);
    let forced = move || !flow.status.get().rekeyed;
    if forced() {
        flow.rekey.set(true);
    }
    let submit = move |_| {
        flow.error.set(None);
        let current = flow.current.get_untracked();
        let Some(new) = flow.pair.checked() else {
            return;
        };
        if current.is_empty() || busy.get_untracked() {
            flow.error
                .set(Some("Type your current passphrase.".to_owned()));
            return;
        }
        if flow.rekey.get_untracked() {
            flow.stage.set(Stage::Lock);
            return;
        }
        busy.set(true);
        let sent = app.call(&ChangePassphrase { current, new });
        leptos::task::spawn_local(async move {
            match sent.await {
                Ok(()) => {
                    flow.close();
                    app.toasts
                        .show("Passphrase changed. Fingerprint unlock is off.");
                },
                Err(ApiError::BadSecret) => {
                    flow.error
                        .set(Some("That is not the current passphrase.".to_owned()));
                },
                Err(error) => flow.error.set(Some(reason(&error))),
            }
            busy.set(false);
        });
    };
    let next = move || {
        if flow.rekey.get() {
            "Next"
        } else {
            "Change passphrase"
        }
    };
    view! {
        <TextField label="Current passphrase" value=flow.current kind=FieldKind::Password autocomplete="off" autofocus=true />
        <NewPassphrase pair=flow.pair label="New passphrase" />
        <label class="wa-check">
            <input
                type="checkbox"
                class="wa-check__box"
                prop:checked=move || flow.rekey.get()
                prop:disabled=forced
                on:change=move |event| flow.rekey.set(event_target_checked(&event))
            />
            "Also protect against old copies (re-key)"
        </label>
        <Show when=forced>
            <p class="wa-dialog__body">"This vault still has the key it was created with: its passphrase changes for good only with a re-key."</p>
        </Show>
        <Limits flow=flow />
        {move || flow.error.get().map(|text| view! { <p class="wa-attempt__error" role="alert">{text}</p> })}
        <div class="wa-dialog__actions">
            <Button variant=ButtonStyle::Text on:click=move |_| flow.close()>"Cancel"</Button>
            <Button variant=ButtonStyle::Text attr:disabled=move || busy.get() on:click=submit>{next}</Button>
        </div>
    }
}

/// What each choice does, and what no choice can do.
#[component]
fn Limits(flow: Flow) -> impl IntoView {
    view! {
        <Show
            when=move || flow.rekey.get()
            fallback=|| view! {
                <p class="wa-dialog__body">"Once your devices sync, the old passphrase opens this vault nowhere. Fingerprint unlock turns off."</p>
            }
        >
            <ul class="wa-rekey__limits">
                <li>"The vault gets a new key and 24 new recovery words. The old passphrase and the old words stop opening it."</li>
                <li>"Copies taken before, such as an old backup or a lost laptop, stay readable with the old passphrase. Nothing can change that."</li>
                <li>"Devices on version 0.4.1 or older must update before they can open the vault again."</li>
                <li>"The vault takes twice the space until you remove the old folder."</li>
            </ul>
        </Show>
    }
}
