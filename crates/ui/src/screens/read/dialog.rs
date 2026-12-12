//! The mark dialog: a kind and a note for a new mark, or changing, finishing or deleting
//! one. The text itself is never touched.

use leptos::prelude::{
    AddAnyAttr, Callable, Callback, ClassAttribute, Effect, ElementChild, Get, GetUntracked,
    IntoView, RwSignal, Set, Show, Signal, component, view,
};
use leptos::task::spawn_local;
use wa_api::{AddMark, DeleteMark, EditMark, MarkSpan, SetMarkDone};
use wa_domain::MarkKind;

use super::kinds::KindPick;
use super::select::Selected;
use crate::components::{Button, ButtonStyle, Dialog, FieldKind, TextField};
use crate::state::{AppState, use_app};

/// What the dialog is about.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Target {
    /// A passage to mark, and its text to show.
    New(Selected, String),
    /// A mark there is.
    Existing(MarkSpan),
}

/// Asks for a kind and a note; `on_done` runs after any change.
#[component]
pub fn MarkDialog(
    /// What it is about; `None` closes it.
    target: RwSignal<Option<Target>>,
    /// Called once a change is stored.
    on_done: Callback<()>,
) -> impl IntoView {
    let app = use_app();
    let open = RwSignal::new(false);
    let kind = RwSignal::new(MarkKind::Fix);
    let note = RwSignal::new(String::new());
    follow(target, open, (kind, note));
    let existing = Signal::derive(move || matches!(target.get(), Some(Target::Existing(_))));
    let quote = move || match target.get() {
        Some(Target::New(_, quote)) => quote,
        Some(Target::Existing(_)) | None => String::new(),
    };
    let act = move |action: Action| {
        let Some(about) = target.get_untracked() else {
            return;
        };
        open.set(false);
        let chosen = (kind.get_untracked(), note.get_untracked());
        send(app, about, action, chosen, on_done);
    };
    let headline = move || {
        if existing.get() {
            "Mark"
        } else {
            "Mark this passage"
        }
    };
    view! {
        <Dialog open=open headline=headline icon="format_quote">
            <Show when=move || !existing.get()>
                <blockquote class="wa-markdialog__quote">{quote}</blockquote>
            </Show>
            <KindPick kind=kind />
            <TextField label="Note (optional)" value=note kind=FieldKind::Multiline />
            <div class="wa-dialog__actions">
                <Show when=move || existing.get()>
                    <Button variant=ButtonStyle::Text icon="delete" on:click=move |_| act(Action::Delete)>"Delete"</Button>
                    <Button variant=ButtonStyle::Text icon="check" on:click=move |_| act(Action::Done)>"Done"</Button>
                </Show>
                <Button variant=ButtonStyle::Text on:click=move |_| open.set(false)>"Cancel"</Button>
                <Button variant=ButtonStyle::Text on:click=move |_| act(Action::Save)>"Save"</Button>
            </div>
        </Dialog>
    }
}

/// Opens the dialog for each new target, filled in; clears the target once it closes.
fn follow(
    target: RwSignal<Option<Target>>,
    open: RwSignal<bool>,
    (kind, note): (RwSignal<MarkKind>, RwSignal<String>),
) {
    Effect::new(move |_| match target.get() {
        Some(Target::New(..)) => {
            note.set(String::new());
            open.set(true);
        },
        Some(Target::Existing(span)) => {
            kind.set(span.kind);
            note.set(span.note);
            open.set(true);
        },
        None => open.set(false),
    });
    Effect::new(move |_| {
        if !open.get() && target.get_untracked().is_some() {
            target.set(None);
        }
    });
}

/// What the writer chose.
#[derive(Clone, Copy)]
enum Action {
    Save,
    Done,
    Delete,
}

/// Stores the change, then tells the reader.
fn send(
    app: AppState,
    about: Target,
    action: Action,
    (kind, note): (MarkKind, String),
    on_done: Callback<()>,
) {
    spawn_local(async move {
        let answer = match (about, action) {
            (Target::New(passage, _), _) => {
                let (page, from, to) = (passage.page, passage.from, passage.to);
                let call = AddMark {
                    page,
                    from,
                    to,
                    kind,
                    note,
                };
                app.call(&call).await.map(|_id| "Marked")
            },
            (Target::Existing(span), Action::Save) => {
                let call = EditMark {
                    id: span.id,
                    kind,
                    note,
                };
                app.call(&call).await.map(|()| "Mark saved")
            },
            (Target::Existing(span), Action::Done) => {
                let call = SetMarkDone {
                    id: span.id,
                    done: true,
                };
                app.call(&call)
                    .await
                    .map(|()| "Done. It stays in the queue under Done.")
            },
            (Target::Existing(span), Action::Delete) => app
                .call(&DeleteMark { id: span.id })
                .await
                .map(|()| "Mark deleted"),
        };
        match answer {
            Ok(said) => {
                app.toasts.show(said);
                on_done.run(());
            },
            Err(error) => app.toasts.error(&error),
        }
    });
}
