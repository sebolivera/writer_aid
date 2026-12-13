//! The re-key's progress and last steps: the 24 new recovery words, then three of them
//! typed back.

use leptos::prelude::{
    AddAnyAttr, ClassAttribute, CollectView, ElementChild, Get, GetUntracked, GlobalAttributes,
    IntoView, OnAttribute, PropAttribute, RwSignal, Set, Show, component, event_target_checked,
    view,
};
use leptos::task::spawn_local;
use wa_api::{ConfirmNewWords, GetNewWords};

use super::rekey::{Flow, Stage};
use crate::clock;
use crate::components::{Button, ButtonStyle, FieldKind, TextField};
use crate::screens::unlock::rules::PHRASE_WORDS;
use crate::screens::unlock::words::WordGrid;
use crate::state::attempt::reason;
use crate::state::use_app;

/// The copy's progress.
#[component]
pub fn Copying(
    /// The dialog's state.
    flow: Flow,
) -> impl IntoView {
    let line = move || {
        let status = flow.status.get();
        if status.total == 0 {
            "Preparing the new vault…".to_owned()
        } else {
            format!("Sent {} of {} files.", status.done, status.total)
        }
    };
    view! {
        <progress
            class="wa-rekey__bar"
            prop:max=move || flow.status.get().total.max(1)
            prop:value=move || flow.status.get().done
        ></progress>
        <p class="wa-dialog__body" role="status">{line}</p>
        <p class="wa-dialog__body">"Keep Writer Aid open. If the connection drops or the app closes, you can resume where it stopped."</p>
    }
}

/// The new words, and "I wrote them down".
#[component]
pub fn NewWords(
    /// The dialog's state.
    flow: Flow,
) -> impl IntoView {
    let app = use_app();
    let words = RwSignal::new(Vec::new());
    let kept = RwSignal::new(false);
    spawn_local(async move {
        match app.call(&GetNewWords).await {
            Ok(found) => words.set(found),
            Err(error) => flow.error.set(Some(reason(&error))),
        }
    });
    view! {
        <p class="wa-dialog__body">"Your vault has a new key. These 24 words replace your old recovery words, which no longer open it. Write them on paper, in order, and keep it somewhere safe."</p>
        <WordGrid words=words />
        {move || flow.error.get().map(|text| view! { <p class="wa-attempt__error" role="alert">{text}</p> })}
        <label class="wa-check">
            <input
                type="checkbox"
                class="wa-check__box"
                prop:checked=move || kept.get()
                on:change=move |event| kept.set(event_target_checked(&event))
            />
            "I wrote them down"
        </label>
        <div class="wa-dialog__actions">
            <Button variant=ButtonStyle::Text attr:disabled=move || !kept.get() on:click=move |_| {
                flow.error.set(None);
                flow.stage.set(Stage::Confirm);
            }>"Next"</Button>
        </div>
    }
}

/// Three positions to type back, different each time.
fn positions(seed: u64) -> [u8; 3] {
    let count = u64::try_from(PHRASE_WORDS).unwrap_or(24);
    let first = seed % count;
    let second = (first + 5 + (seed / count) % 7) % count;
    let third = (second + 5 + (seed / (count * 7)) % 7) % count;
    let mut picked = [first, second, third].map(|at| u8::try_from(at + 1).unwrap_or(1));
    picked.sort_unstable();
    picked
}

/// Three of the new words, typed from the paper copy.
#[component]
pub fn Confirm(
    /// The dialog's state.
    flow: Flow,
) -> impl IntoView {
    let app = use_app();
    let seed = u64::try_from(clock::now().millis()).unwrap_or(0) / 1_000;
    let asked = positions(seed);
    let typed = asked.map(|_at| RwSignal::new(String::new()));
    let busy = RwSignal::new(false);
    let finish = move |_| {
        let words: Vec<(u8, String)> = asked
            .iter()
            .zip(typed)
            .map(|(at, word)| (*at, word.get_untracked()))
            .collect();
        busy.set(true);
        spawn_local(async move {
            match app.call(&ConfirmNewWords { words }).await {
                Ok(status) => {
                    flow.status.set(status);
                    flow.close();
                    app.toasts.show("Re-key complete. Your other devices follow when you unlock them with the new passphrase.");
                },
                Err(error) => flow.error.set(Some(reason(&error))),
            }
            busy.set(false);
        });
    };
    let fields = asked
        .iter()
        .zip(typed)
        .map(|(at, value)| view! { <TextField label=format!("Word {at}") value=value kind=FieldKind::Exact autocomplete="off" /> })
        .collect_view();
    view! {
        <p class="wa-dialog__body">"Type these three words from your paper copy. The re-key ends once they match."</p>
        {fields}
        <Show when=move || flow.error.get().is_some()>
            <p class="wa-attempt__error" role="alert">{move || flow.error.get()}</p>
        </Show>
        <div class="wa-dialog__actions">
            <Button variant=ButtonStyle::Text on:click=move |_| flow.stage.set(Stage::Words)>"Show the words again"</Button>
            <Button variant=ButtonStyle::Text attr:disabled=move || busy.get() on:click=finish>"Finish"</Button>
        </div>
    }
}

#[cfg(test)]
mod tests {
    use super::positions;

    #[test]
    fn three_different_positions_within_the_phrase() {
        for seed in 0..2_000 {
            let [a, b, c] = positions(seed);
            assert!(
                a < b && b < c && (1..=24).contains(&c),
                "{seed}: {a} {b} {c}"
            );
        }
    }
}
