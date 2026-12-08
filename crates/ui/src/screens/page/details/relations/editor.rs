//! The dialog that adds, changes or removes one relationship. The other page is found with
//! the sheet's page picker; ready-made labels fill both directions at once.

use leptos::prelude::{
    AddAnyAttr, AriaAttributes, Callback, ClassAttribute, CollectView, Effect, ElementChild, Get,
    GetUntracked, GlobalAttributes, IntoAny, IntoView, Memo, OnAttribute, PropAttribute, RwSignal,
    Set, Show, Signal, Update, With, WithUntracked, component, event_target_value, view,
};
use leptos::task::spawn_local;
use wa_api::{ApiError, RemoveRelation, SaveRelation};
use wa_domain::PageId;

use super::super::super::changes;
use super::super::super::sheet::links::Picker;
use super::super::super::text::shown_title;
use super::form::{Form, choices};
use crate::components::{Button, ButtonStyle, Chip, ChipStyle, Dialog, Icon};
use crate::state::{AppState, use_app};

/// The relationship dialog, open while `open` is true, editing `form`.
#[component]
pub fn Editor(
    /// Shown while true.
    open: RwSignal<bool>,
    /// What it edits; set before opening.
    form: RwSignal<Form>,
) -> impl IntoView {
    let app = use_app();
    let removing = RwSignal::new(false);
    let name = move |id: Option<PageId>| title_of(app, id);
    let this = move || name(form.with(|form| form.page));
    let other = move || {
        let id = form.with(|form| form.other);
        id.map_or_else(|| "the other page".to_owned(), |id| name(Some(id)))
    };
    let headline = move || {
        if form.with(|form| form.id.is_some()) {
            "Change relationship"
        } else {
            "Add a relationship"
        }
    };
    let problem = move || form.with(Form::problem);
    Effect::new(move |_| {
        if open.get() {
            removing.set(false);
        }
    });
    view! {
        <Dialog open=open headline=headline icon="link">
            <div class="wa-dialog__body wa-relation-form">
                <OtherPage open=open form=form />
                <Choices form=form />
                <TextLine form=form label=Memo::new(move |_| format!("What {} is to {}", other(), this())) part=Part::Role />
                <TextLine form=form label=Memo::new(move |_| format!("What {} is to {}", this(), other())) part=Part::Reverse />
                <TextLine form=form label=Memo::new(|_| "Note".to_owned()) part=Part::Note />
                <p class="wa-relation-form__hint">{move || problem().unwrap_or("")}</p>
            </div>
            <div class="wa-dialog__actions">
                <Show when=move || form.with(|form| form.id.is_some())>
                    <Button variant=ButtonStyle::Text class="wa-relation-form__remove" on:click=move |_| remove(app, form, open, removing)>
                        {move || if removing.get() { "Remove for good" } else { "Remove" }}
                    </Button>
                </Show>
                <Button variant=ButtonStyle::Text on:click=move |_| open.set(false)>"Cancel"</Button>
                <Button variant=ButtonStyle::Filled attr:disabled=move || problem().is_some() on:click=move |_| save(app, form, open)>
                    "Save"
                </Button>
            </div>
        </Dialog>
    }
}

/// The page at the other end: a pill once picked, else the sheet's page picker.
#[component]
fn OtherPage(open: RwSignal<bool>, form: RwSignal<Form>) -> impl IntoView {
    let app = use_app();
    let picking = RwSignal::new(false);
    Effect::new(move |_| {
        if open.get() {
            picking.set(form.with_untracked(|form| form.other.is_none()));
        }
    });
    let other = move || title_of(app, form.with(|form| form.other));
    let skip = Memo::new(move |_| form.with(|form| form.page.into_iter().collect::<Vec<_>>()));
    let pick = Callback::new(move |id: PageId| {
        form.update(|form| form.other = Some(id));
        picking.set(false);
    });
    view! {
        <div class="wa-sheet-field wa-sheet-field--wide">
            <span class="wa-sheet-field__label">"Related page"</span>
            <div class="wa-sheet-pills">
                <Show when=move || !picking.get() && form.with(|form| form.other.is_some())>
                    <span class="wa-chip wa-chip--assist wa-sheet-pill">
                        <span class="wa-sheet-pill__link"><span class="wa-sheet-pill__title">{other}</span></span>
                        <button type="button" class="wa-sheet-pill__remove" aria-label="Pick another page" title="Pick another page" on:click=move |_| picking.set(true)>
                            <Icon name="close" />
                        </button>
                    </span>
                </Show>
                <Show when=move || !picking.get() && form.with(|form| form.other.is_none())>
                    <button type="button" class="wa-chip wa-chip--assist" on:click=move |_| picking.set(true)>
                        <Icon name="add_link" />
                        "Pick a page"
                    </button>
                </Show>
                <Show when=move || picking.get()>
                    <Picker kind=None skip=skip noun="page".to_owned() pick=pick open=picking />
                </Show>
            </div>
        </div>
    }
}

/// The ready-made labels; one fills both directions.
#[component]
fn Choices(form: RwSignal<Form>) -> impl IntoView {
    let chips = choices().into_iter().map(|label| {
        view! {
            <Chip
                variant=ChipStyle::Filter
                selected=Signal::derive(move || form.with(|form| form.role == label))
                on:click=move |_| form.update(|form| form.choose(label))
            >
                {label}
            </Chip>
        }
    });
    view! {
        <div class="wa-relation-form__chips" role="group" aria-label="Ready-made relationships">
            {chips.collect_view()}
        </div>
    }
}

/// Which text of the form a [`TextLine`] edits.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    /// What the other page is to this one.
    Role,
    /// What this page is to the other one.
    Reverse,
    /// The note.
    Note,
}

/// One labelled text box of the form; the note gets several lines.
#[component]
fn TextLine(form: RwSignal<Form>, label: Memo<String>, part: Part) -> impl IntoView {
    let value = move || form.with(|form| field(form, part).clone());
    let set = move |text: String| form.update(|form| *field_mut(form, part) = text);
    let input = if part == Part::Note {
        view! {
            <textarea class="wa-sheet-field__input" rows="2" prop:value=value
                on:input=move |event| set(event_target_value(&event))></textarea>
        }
        .into_any()
    } else {
        view! {
            <input class="wa-sheet-field__input" autocomplete="off" prop:value=value
                on:input=move |event| set(event_target_value(&event)) />
        }
        .into_any()
    };
    view! {
        <label class="wa-sheet-field wa-sheet-field--wide">
            <span class="wa-sheet-field__label">{move || label.get()}</span>
            {input}
        </label>
    }
}

const fn field(form: &Form, part: Part) -> &String {
    match part {
        Part::Role => &form.role,
        Part::Reverse => &form.reverse,
        Part::Note => &form.note,
    }
}

const fn field_mut(form: &mut Form, part: Part) -> &mut String {
    match part {
        Part::Role => &mut form.role,
        Part::Reverse => &mut form.reverse,
        Part::Note => &mut form.note,
    }
}

/// The title of page `id`, as shown.
fn title_of(app: AppState, id: Option<PageId>) -> String {
    app.titles.with(|titles| {
        let entry = titles.iter().find(|entry| Some(entry.id) == id);
        entry.map_or_else(
            || "a missing page".to_owned(),
            |entry| shown_title(&entry.title),
        )
    })
}

fn save(app: AppState, form: RwSignal<Form>, open: RwSignal<bool>) {
    let shown = form.get_untracked();
    if shown.problem().is_some() {
        return;
    }
    let call = SaveRelation {
        id: shown.id,
        base: shown.base.clone(),
        draft: shown.draft(),
    };
    spawn_local(async move {
        match app.call(&call).await {
            Ok(_id) => {
                open.set(false);
                changes::bump_relations();
            },
            Err(ApiError::Invalid(_)) if shown.id.is_some() => {
                open.set(false);
                changes::bump_relations();
                app.toasts.show(
                    "Not saved: it or one of its pages changed meanwhile. Here is what it says now.",
                );
            },
            Err(error) => app.toasts.error(&error),
        }
    });
}

fn remove(app: AppState, form: RwSignal<Form>, open: RwSignal<bool>, removing: RwSignal<bool>) {
    if !removing.get_untracked() {
        removing.set(true);
        return;
    }
    let Some(id) = form.with_untracked(|form| form.id) else {
        return;
    };
    spawn_local(async move {
        match app.call(&RemoveRelation { id }).await {
            Ok(()) => {
                open.set(false);
                changes::bump_relations();
                app.toasts.show("Relationship removed");
            },
            Err(error) => app.toasts.error(&error),
        }
    });
}
