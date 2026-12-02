//! Recovery: the 24 words in one paste box, and a new passphrase.

use leptos::ev::SubmitEvent;
use leptos::prelude::{
    AddAnyAttr, AriaAttributes, ClassAttribute, ElementChild, Get, GetUntracked, IntoView, Memo,
    OnAttribute, RwSignal, Set, Signal, With, component, view,
};
use leptos::task::spawn_local;
use wa_api::{ApiError, RecoverVault};

use super::create::{NewPassphrase, Pair};
use super::flow::Flow;
use super::rules::{self, PHRASE_WORDS};
use super::title::StepTitle;
use crate::components::{Button, FieldKind, TextField};
use crate::platform::focus;
use crate::state::{AppState, use_app};

/// The recovery form.
#[component]
pub fn Recover(
    /// The screen's state.
    flow: Flow,
) -> impl IntoView {
    let app = use_app();
    let phrase = RwSignal::new(String::new());
    let pair = Pair::default();
    let wrong = RwSignal::new(false);
    let busy = flow.recovering;
    let words = Memo::new(move |_| phrase.with(|text| rules::recovery_words(text)));
    let short = move || pair.tried.get() && words.with(Vec::len) != PHRASE_WORDS;
    let support = move || {
        if wrong.get() {
            "These words do not open this vault. Check their order.".to_owned()
        } else {
            format!("{} of {PHRASE_WORDS} words", words.with(Vec::len))
        }
    };
    let submit = move |event: SubmitEvent| {
        event.prevent_default();
        let passphrase = pair.checked();
        if short() {
            focus::first_invalid();
        }
        if let Some(new_passphrase) = passphrase.filter(|_text| !short() && !busy.get_untracked()) {
            let call = RecoverVault {
                phrase: words.get_untracked(),
                new_passphrase,
            };
            recover(app, call, (pair, phrase), (wrong, busy));
        }
    };
    view! {
        <form class="wa-unlock__step" on:submit=submit aria-labelledby="wa-recover-title">
            <StepTitle flow=flow id="wa-recover-title" title="Recover with 24 words" />
            <p class="wa-unlock__text">"Type or paste the words in order, then choose a new passphrase."</p>
            <TextField
                label="Recovery words"
                value=phrase
                kind=FieldKind::Words
                autocomplete="off"
                autofocus=true
                support=Signal::derive(move || Some(support()))
                error=Signal::derive(move || wrong.get() || short())
            />
            <NewPassphrase pair=pair label="New passphrase" />
            <div class="wa-unlock__actions">
                <Button submit=true attr:disabled=move || busy.get()>
                    {move || if busy.get() { "Recovering…" } else { "Recover" }}
                </Button>
            </div>
        </form>
    }
}

fn recover(
    app: AppState,
    call: RecoverVault,
    (pair, phrase): (Pair, RwSignal<String>),
    (wrong, busy): (RwSignal<bool>, RwSignal<bool>),
) {
    busy.set(true);
    wrong.set(false);
    spawn_local(async move {
        match app.call(&call).await {
            Ok(()) => {
                pair.clear();
                phrase.set(String::new());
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
