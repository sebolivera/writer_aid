//! The sheet of a story-bible page (character, place, lore).
//!
//! The template's fields sit above the text, edited in place and saved with the metadata.
//! The sheet folds down to its header, and stays folded from page to page until unfolded.

pub mod field;
pub mod find;
pub mod links;

use leptos::either::EitherOf5;
use leptos::prelude::{
    AddAnyAttr, ArcRwSignal, AriaAttributes, ClassAttribute, CollectView, ElementChild, Get,
    GlobalAttributes, IntoAny, IntoView, Memo, Update, With, component, view,
};
use wa_domain::{Behavior, FieldDef, FieldType, FieldValue, TemplateSpec, builtin};

use self::field::{ChoiceValue, NumberValue, TextValue};
use self::links::LinkValues;
use super::session::PageState;
use super::text::{initials, shown_title};
use crate::components::{Icon, IconButton, aria_bool};

thread_local! {
    static OPEN: ArcRwSignal<bool> = ArcRwSignal::new(true);
}

fn open() -> bool {
    OPEN.with(Get::get)
}

fn toggle() {
    OPEN.with(|open| open.update(|open| *open = !*open));
}

/// The sheet, for pages whose kind is a story-bible kind with fields.
#[component]
pub fn Sheet(
    /// The page on screen.
    state: PageState,
) -> impl IntoView {
    let spec = Memo::new(move |_| {
        state.view.with(|view| {
            view.as_ref()
                .and_then(|view| view.template.clone())
                .filter(|spec| spec.behavior == Behavior::Bible && !spec.fields.is_empty())
        })
    });
    move || {
        spec.get()
            .map(|spec| view! { <Card state=state spec=spec /> })
    }
}

#[component]
fn Card(state: PageState, spec: TemplateSpec) -> impl IntoView {
    let person = spec.kind.as_str() == builtin::CHARACTER;
    let icon = spec.icon.clone();
    let fields = spec
        .fields
        .into_iter()
        .map(|def| view! { <Field state=state def=def /> })
        .collect_view();
    view! {
        <section class="wa-card wa-card--outlined wa-sheet-card" aria-label="Sheet">
            <header class="wa-sheet-card__header">
                <span class="wa-avatar wa-avatar--lg" aria-hidden="true">
                    {move || {
                        if person {
                            initials(&state.meta.with(|meta| meta.title.clone())).into_any()
                        } else {
                            view! { <Icon name=icon.clone() /> }.into_any()
                        }
                    }}
                </span>
                <div class="wa-sheet-card__heading">
                    <h2 class="wa-card__title">{move || state.meta.with(|meta| shown_title(&meta.title))}</h2>
                    <p class="wa-card__subtitle">{move || subtitle(state)}</p>
                </div>
                <IconButton
                    icon="expand_more"
                    label=move || if open() { "Fold the sheet" } else { "Unfold the sheet" }
                    class="wa-sheet-card__fold"
                    attr:aria-expanded=move || aria_bool(open())
                    on:click=move |_| toggle()
                />
            </header>
            <div class="wa-sheet-card__fields" hidden=move || !open()>{fields}</div>
        </section>
    }
}

/// The first chosen option and the synopsis: "Protagonist · Junior archivist".
fn subtitle(state: PageState) -> String {
    state.meta.with(|meta| {
        let choice = meta.fields.values().find_map(|value| {
            if let FieldValue::Choice(option) = value {
                Some(option.clone())
            } else {
                None
            }
        });
        let synopsis = Some(meta.synopsis.trim().to_owned()).filter(|text| !text.is_empty());
        [choice, synopsis]
            .into_iter()
            .flatten()
            .collect::<Vec<_>>()
            .join(" · ")
    })
}

/// One field, by its type.
#[component]
fn Field(state: PageState, def: FieldDef) -> impl IntoView {
    let FieldDef {
        key,
        label,
        ty,
        help,
    } = def;
    match ty {
        FieldType::Text => {
            EitherOf5::A(view! { <TextValue state=state key=key label=label help=help /> })
        },
        FieldType::Number => {
            EitherOf5::B(view! { <NumberValue state=state key=key label=label help=help /> })
        },
        FieldType::Choice { options } => {
            EitherOf5::C(view! { <ChoiceValue state=state key=key label=label options=options /> })
        },
        FieldType::Link { kind } => EitherOf5::D(
            view! { <LinkValues state=state key=key label=label kind=kind many=false /> },
        ),
        FieldType::Links { kind } => EitherOf5::E(
            view! { <LinkValues state=state key=key label=label kind=kind many=true /> },
        ),
    }
}
