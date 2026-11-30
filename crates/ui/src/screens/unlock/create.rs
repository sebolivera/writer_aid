//! A new vault, step one: choosing the passphrase (shared with recovery).

use leptos::ev::SubmitEvent;
use leptos::prelude::{
    AddAnyAttr, AriaAttributes, ClassAttribute, ElementChild, Get, GetUntracked, IntoView, Memo,
    OnAttribute, RwSignal, Set, Signal, With, component, view,
};
use leptos::task::spawn_local;
use wa_api::CreateVault;

use super::Step;
use super::rules::{self, Strength};
use crate::components::{Button, ButtonStyle, FieldKind, TextField};
use crate::state::{AppState, use_app};

/// A passphrase typed twice, with the live rule hint.
#[derive(Clone, Copy, Debug, Default)]
pub struct Pair {
    /// The passphrase.
    pub first: RwSignal<String>,
    /// The same, again.
    pub again: RwSignal<String>,
    /// Set once the writer tried to go on, so errors show from then on.
    pub tried: RwSignal<bool>,
}

impl Pair {
    /// The passphrase if it meets the rule and both fields match; marks the attempt.
    pub fn checked(self) -> Option<String> {
        self.tried.set(true);
        let first = self.first.get_untracked();
        let fine =
            rules::strength(&first) == Strength::Enough && first == self.again.get_untracked();
        fine.then_some(first)
    }

    /// Forgets what was typed.
    pub fn clear(self) {
        self.first.set(String::new());
        self.again.set(String::new());
    }
}

/// The two passphrase fields.
#[component]
pub fn NewPassphrase(
    /// What they hold.
    pair: Pair,
    /// Label of the first field.
    label: &'static str,
    /// Focus the first field when it appears.
    #[prop(optional)]
    autofocus: bool,
) -> impl IntoView {
    let strength = Memo::new(move |_| pair.first.with(|text| rules::strength(text)));
    let weak = move || pair.tried.get() && strength.get() != Strength::Enough;
    let differ = move || pair.tried.get() && pair.first.with(|a| pair.again.with(|b| a != b));
    view! {
        <TextField
            label=label
            value=pair.first
            kind=FieldKind::Password
            autocomplete="off"
            autofocus=autofocus
            support=Signal::derive(move || Some(rules::hint(strength.get())))
            error=Signal::derive(weak)
        />
        <TextField
            label="The same, again"
            value=pair.again
            kind=FieldKind::Password
            autocomplete="off"
            support=Signal::derive(move || differ().then(|| "The two passphrases differ.".to_owned()))
            error=Signal::derive(differ)
        />
    }
}

/// Choose a passphrase, then create the vault and show its recovery words.
#[component]
pub fn Create(
    /// The screen's step.
    step: RwSignal<Step>,
    /// Receives the new vault's recovery words.
    words: RwSignal<Vec<String>>,
) -> impl IntoView {
    let app = use_app();
    let pair = Pair::default();
    let busy = RwSignal::new(false);
    let submit = move |event: SubmitEvent| {
        event.prevent_default();
        if let Some(passphrase) = pair.checked().filter(|_text| !busy.get_untracked()) {
            create(app, passphrase, pair, busy, (step, words));
        }
    };
    view! {
        <form class="wa-unlock__step" on:submit=submit aria-labelledby="wa-create-title">
            <h2 class="wa-unlock__title" id="wa-create-title">"Choose a passphrase"</h2>
            <p class="wa-unlock__text">
                "It opens your writing on this device. Nobody can reset it, so pick words you will remember."
            </p>
            <NewPassphrase pair=pair label="Passphrase" autofocus=true />
            <div class="wa-unlock__actions">
                <Button submit=true attr:disabled=move || busy.get()>
                    {move || if busy.get() { "Creating…" } else { "Create vault" }}
                </Button>
                <Button variant=ButtonStyle::Text on:click=move |_| step.set(Step::Start)>"Back"</Button>
            </div>
        </form>
    }
}

fn create(
    app: AppState,
    passphrase: String,
    pair: Pair,
    busy: RwSignal<bool>,
    (step, words): (RwSignal<Step>, RwSignal<Vec<String>>),
) {
    busy.set(true);
    spawn_local(async move {
        match app.call(&CreateVault { passphrase }).await {
            Ok(created) => {
                pair.clear();
                words.set(created.recovery_phrase);
                step.set(Step::Words);
                app.refresh_session();
            },
            Err(error) => app.toasts.error(&error),
        }
        busy.set(false);
    });
}
