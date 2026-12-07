//! The writing sprint on the page: a small indicator next to the words while one runs, and
//! the dialog that starts, pauses and stops it (from the page menu or the indicator).

use leptos::prelude::{
    AddAnyAttr, AriaAttributes, ClassAttribute, Effect, ElementChild, Get, GetUntracked, IntoAny,
    IntoView, OnAttribute, RwSignal, Set, Show, component, view,
};

use crate::components::{Button, ButtonStyle, Dialog, Segmented};
use crate::state::sprint::timer::LENGTHS;
use crate::state::{use_app, use_sprint};

/// "18:02 · +312" while a sprint runs; a tap opens the sprint dialog.
#[component]
pub fn SprintChip() -> impl IntoView {
    let sprint = use_sprint();
    let paused = move || sprint.current().is_some_and(|s| s.is_paused());
    let label = move || {
        let state = if paused() { "paused" } else { "left" };
        format!(
            "Writing sprint: {} {state}, {} words. Open to pause or stop.",
            sprint.left_text(),
            sprint.net()
        )
    };
    view! {
        <Show when=move || sprint.current().is_some()>
            <button
                type="button"
                class="wa-page-sprint"
                class:wa-page-sprint--paused=paused
                aria-label=label
                on:click=move |_| sprint.dialog().set(true)
            >
                <span class="wa-page-sprint__time">{move || sprint.left_text()}</span>
                <span class="wa-page-sprint__words">{move || format!("+{}", sprint.net())}</span>
            </button>
        </Show>
    }
}

/// Picks a length and starts a sprint; while one runs, offers Pause or Resume, and Stop.
#[component]
pub fn SprintDialog() -> impl IntoView {
    let sprint = use_sprint();
    let body = move || match sprint.current().map(|s| s.is_paused()) {
        None => view! { <StartForm /> }.into_any(),
        Some(paused) => view! { <Running paused=paused /> }.into_any(),
    };
    view! {
        <Dialog open=sprint.dialog() headline="Writing sprint" icon="edit_note">
            {body}
        </Dialog>
    }
}

/// The lengths, with the last one chosen in this session picked, and Start.
#[component]
fn StartForm() -> impl IntoView {
    let app = use_app();
    let sprint = use_sprint();
    let open = sprint.dialog();
    let length = RwSignal::new(sprint.last_length());
    Effect::new(move |_| {
        if open.get() {
            length.set(sprint.last_length());
        }
    });
    let start = move |_| {
        open.set(false);
        sprint.start(app, length.get_untracked());
    };
    view! {
        <p class="wa-dialog__body">"Write for a set time. The words you add are counted as you go."</p>
        <Segmented
            label="Sprint length"
            options=LENGTHS.to_vec()
            selected=length
            on_select=move |chosen| length.set(chosen)
        />
        <div class="wa-dialog__actions">
            <Button variant=ButtonStyle::Text on:click=move |_| open.set(false)>"Cancel"</Button>
            <Button variant=ButtonStyle::Text on:click=start>"Start"</Button>
        </div>
    }
}

/// Where the running sprint stands, with Stop and Pause (or Resume).
#[component]
fn Running(
    /// Whether the clock is held.
    paused: bool,
) -> impl IntoView {
    let app = use_app();
    let sprint = use_sprint();
    let open = sprint.dialog();
    let lead = if paused { "Paused with" } else { "Still" };
    let line = move || {
        format!(
            "{lead} {} to go, {} words so far.",
            sprint.left_text(),
            sprint.net()
        )
    };
    let stop = move |_| {
        open.set(false);
        sprint.stop(app);
    };
    let toggle = move |_| {
        open.set(false);
        sprint.toggle_pause();
    };
    view! {
        <p class="wa-dialog__body">{line}</p>
        <div class="wa-dialog__actions">
            <Button variant=ButtonStyle::Text on:click=stop>"Stop sprint"</Button>
            <Button variant=ButtonStyle::Text on:click=toggle>
                {if paused { "Resume" } else { "Pause" }}
            </Button>
        </div>
    }
}
