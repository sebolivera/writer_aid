//! Sheet fields holding text, a number or one option. Text is saved after a pause, a choice
//! at once; an emptied field is removed from the page.

use leptos::prelude::{
    AddAnyAttr, AriaAttributes, ClassAttribute, CollectView, ElementChild, Get, GlobalAttributes,
    IntoView, Memo, OnAttribute, PropAttribute, Signal, With, component, event_target_value, view,
};
use wa_api::EditableMeta;
use wa_domain::{FieldKey, FieldValue};

use super::super::session::PageState;
use crate::components::{Chip, ChipStyle};
use crate::state::use_app;

/// Sets or removes (`None`) one sheet value.
pub fn put(meta: &mut EditableMeta, key: FieldKey, value: Option<FieldValue>) {
    match value {
        Some(value) => {
            meta.fields.insert(key, value);
        },
        None => {
            meta.fields.remove(&key);
        },
    }
}

/// The value stored under `key` (tracked).
pub fn value_of(state: PageState, key: &FieldKey) -> Option<FieldValue> {
    state.meta.with(|meta| meta.fields.get(key).cloned())
}

/// Free text, on as many lines as it needs.
#[component]
pub fn TextValue(
    /// The page on screen.
    state: PageState,
    /// Where the value is stored.
    key: FieldKey,
    /// The field's name.
    label: String,
    /// A hint shown while it is empty.
    help: String,
) -> impl IntoView {
    let app = use_app();
    let shown_key = key.clone();
    let shown = Memo::new(move |_| match value_of(state, &shown_key) {
        Some(FieldValue::Text(text)) => text,
        _ => String::new(),
    });
    let input = move |event| {
        let text = event_target_value(&event);
        let key = key.clone();
        let value = (!text.trim().is_empty()).then_some(FieldValue::Text(text));
        state.edit(app, true, move |meta| put(meta, key, value));
    };
    view! {
        <label class="wa-sheet-field wa-sheet-field--wide">
            <span class="wa-sheet-field__label">{label}</span>
            <textarea
                class="wa-sheet-field__input"
                rows="1"
                placeholder=help
                prop:value=move || shown.get()
                on:input=input
            ></textarea>
        </label>
    }
}

/// A whole number; anything else is left unsaved.
#[component]
pub fn NumberValue(
    /// The page on screen.
    state: PageState,
    /// Where the value is stored.
    key: FieldKey,
    /// The field's name.
    label: String,
    /// A hint shown while it is empty.
    help: String,
) -> impl IntoView {
    let app = use_app();
    let shown_key = key.clone();
    let shown = Memo::new(move |_| match value_of(state, &shown_key) {
        Some(FieldValue::Number(number)) => number.to_string(),
        _ => String::new(),
    });
    let input = move |event| {
        let text = event_target_value(&event);
        let key = key.clone();
        let value = match text.trim() {
            "" => None,
            digits => match digits.parse::<i64>() {
                Ok(number) => Some(FieldValue::Number(number)),
                Err(_not_a_number) => return,
            },
        };
        state.edit(app, true, move |meta| put(meta, key, value));
    };
    view! {
        <label class="wa-sheet-field">
            <span class="wa-sheet-field__label">{label}</span>
            <input
                class="wa-sheet-field__input"
                inputmode="numeric"
                autocomplete="off"
                placeholder=help
                prop:value=move || shown.get()
                on:input=input
            />
        </label>
    }
}

/// One option out of a few, as filter chips; tapping the chosen one clears it.
#[component]
pub fn ChoiceValue(
    /// The page on screen.
    state: PageState,
    /// Where the value is stored.
    key: FieldKey,
    /// The field's name.
    label: String,
    /// The options, in order.
    options: Vec<String>,
) -> impl IntoView {
    let app = use_app();
    let shown_key = key.clone();
    let chosen = Memo::new(move |_| match value_of(state, &shown_key) {
        Some(FieldValue::Choice(option)) => Some(option),
        _ => None,
    });
    let chips = options
        .into_iter()
        .map(move |option| {
            let key = key.clone();
            let mine = option.clone();
            let text = option.clone();
            let on = Signal::derive(move || chosen.with(|chosen| chosen.as_ref() == Some(&mine)));
            let pick = move |_| {
                let value = (!on.get()).then(|| FieldValue::Choice(option.clone()));
                let key = key.clone();
                state.edit(app, false, move |meta| put(meta, key, value));
            };
            view! { <Chip variant=ChipStyle::Filter selected=on on:click=pick>{text}</Chip> }
        })
        .collect_view();
    let name = label.clone();
    view! {
        <div class="wa-sheet-field wa-sheet-field--wide" role="group" aria-label=name>
            <span class="wa-sheet-field__label">{label}</span>
            <div class="wa-chip-set">{chips}</div>
        </div>
    }
}
