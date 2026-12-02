//! "Stop for today": asks what happens next, keeps the answer as the bridge note (shown on
//! the desk of every synced device), then offers to lock.

use leptos::either::Either;
use leptos::prelude::{
    AddAnyAttr, ClassAttribute, Effect, ElementChild, Get, GetUntracked, IntoView, RwSignal, Set,
    Update, With, WithUntracked, component, view,
};
use leptos::task::spawn_local;
use wa_api::SetBridge;
use wa_domain::{BridgeNote, PageId};

use super::DeskData;
use super::bridge::resume;
use crate::clock;
use crate::components::{Button, ButtonStyle, Dialog, FieldKind, TextField};
use crate::state::{AppState, use_app};

/// The state of the dialog.
#[derive(Clone, Copy, Debug)]
struct Stop {
    open: RwSignal<bool>,
    text: RwSignal<String>,
    saved: RwSignal<bool>,
    busy: RwSignal<bool>,
}

/// The dialog; `open` shows it.
#[component]
pub fn StopDialog(
    /// Whether it shows.
    open: RwSignal<bool>,
    /// The desk's data, updated with the new note.
    data: DeskData,
) -> impl IntoView {
    let app = use_app();
    let stop = Stop {
        open,
        text: RwSignal::new(String::new()),
        saved: RwSignal::new(false),
        busy: RwSignal::new(false),
    };
    Effect::new(move |_| {
        if open.get() {
            stop.saved.set(false);
            stop.text.set(String::new());
        }
    });
    let headline = move || {
        if stop.saved.get() {
            "Noted for next time"
        } else {
            "What happens next?"
        }
    };
    view! {
        <Dialog open=open headline=headline icon="bookmark">
            {move || if stop.saved.get() {
                Either::Left(done(app, stop))
            } else {
                Either::Right(ask(app, data, stop))
            }}
        </Dialog>
    }
}

/// The question, the answer field, and Save.
fn ask(app: AppState, data: DeskData, stop: Stop) -> impl IntoView {
    let empty = move || stop.busy.get() || stop.text.with(|answer| answer.trim().is_empty());
    view! {
        <p class="wa-dialog__body">
            "A line or two for your next session: where the scene goes, what to fix, what you wonder about."
        </p>
        <TextField label="Next time…" value=stop.text kind=FieldKind::Multiline autofocus=true />
        <div class="wa-dialog__actions">
            <Button variant=ButtonStyle::Text on:click=move |_| stop.open.set(false)>"Not now"</Button>
            <Button variant=ButtonStyle::Tonal on:click=move |_| save(app, data, stop) attr:disabled=empty>
                "Save the note"
            </Button>
        </div>
    }
}

/// Thanks, and Lock now.
fn done(app: AppState, stop: Stop) -> impl IntoView {
    let lock = move |_| {
        stop.open.set(false);
        app.lock_now();
    };
    view! {
        <p class="wa-dialog__body">"Your note will be waiting on the desk, on every device you sync."</p>
        <div class="wa-dialog__actions">
            <Button variant=ButtonStyle::Text on:click=move |_| stop.open.set(false)>"Close"</Button>
            <Button icon="lock" on:click=lock>"Lock now"</Button>
        </div>
    }
}

/// Stores the answer as the bridge note and shows it on the desk.
fn save(app: AppState, data: DeskData, stop: Stop) {
    let answer = stop.text.get_untracked().trim().to_owned();
    if answer.is_empty() || stop.busy.get_untracked() {
        return;
    }
    stop.busy.set(true);
    let page = note_page(app, data);
    spawn_local(async move {
        let call = SetBridge {
            text: answer.clone(),
            page,
        };
        match app.call(&call).await {
            Ok(()) => {
                remember(data, answer, page);
                stop.saved.set(true);
            },
            Err(error) => app.toasts.error(&error),
        }
        stop.busy.set(false);
    });
}

/// The page the note is about: the open page, else where "Continue writing" leads.
fn note_page(app: AppState, data: DeskData) -> Option<PageId> {
    app.current_page.get_untracked().or_else(|| {
        let (note, last) = data.bridge.get_untracked()?;
        let noted = note.and_then(|note| note.page);
        data.manuscript
            .with_untracked(|pages| {
                resume(last, noted, pages.as_deref().unwrap_or_default(), |_id| {
                    true
                })
            })
            .map(|to| to.page)
    })
}

/// Shows the new note on the desk at once.
fn remember(data: DeskData, text: String, page: Option<PageId>) {
    let note = BridgeNote {
        text,
        written: clock::now(),
        page,
        extra: wa_domain::Extra::new(),
    };
    data.bridge.update(|reply| match reply {
        Some((current, _last)) => *current = Some(note),
        None => *reply = Some((Some(note), None)),
    });
}
