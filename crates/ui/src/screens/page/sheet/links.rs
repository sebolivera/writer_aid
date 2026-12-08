//! Sheet fields that link to other pages: pills that open the page and can be removed, and
//! a picker that finds pages as the writer types (Enter takes the first, Escape closes).

use leptos::ev::{FocusEvent, KeyboardEvent, PointerEvent};
use leptos::html;
use leptos::prelude::{
    AriaAttributes, BindAttribute, Callable, Callback, ClassAttribute, CollectView, ElementChild,
    For, Get, GetUntracked, GlobalAttributes, IntoView, Memo, NodeRef, NodeRefAttribute,
    OnAttribute, RwSignal, Set, Show, With, WithUntracked, component, view,
};
use wa_api::TitleEntry;
use wa_domain::{FieldKey, FieldValue, KindKey, PageId};
use wasm_bindgen::{JsCast as _, JsValue};
use web_sys::Node;

use super::super::session::PageState;
use super::super::text::{kind_icon, kind_name, shown_title};
use super::field::{put, value_of};
use super::find::suggestions;
use crate::components::Icon;
use crate::state::use_app;

/// The pages a stored value links to.
fn linked(value: Option<FieldValue>) -> Vec<PageId> {
    match value {
        Some(FieldValue::Link(id)) => vec![id],
        Some(FieldValue::Links(ids)) => ids,
        _ => Vec::new(),
    }
}

/// The value to store for these pages; nothing when there are none.
fn stored(ids: Vec<PageId>, many: bool) -> Option<FieldValue> {
    if many {
        (!ids.is_empty()).then_some(FieldValue::Links(ids))
    } else {
        ids.first().copied().map(FieldValue::Link)
    }
}

/// What a picker looks for: "place", or "page" when any kind will do.
fn noun(kind: Option<&KindKey>) -> String {
    kind.map_or_else(
        || "page".to_owned(),
        |kind| kind_name(kind.as_str()).to_lowercase(),
    )
}

/// A link field: one page, or several with `many`.
#[component]
pub fn LinkValues(
    /// The page on screen.
    state: PageState,
    /// Where the value is stored.
    key: FieldKey,
    /// The field's name.
    label: String,
    /// The kind linked pages must have, if any.
    kind: Option<KindKey>,
    /// Several pages instead of one.
    many: bool,
) -> impl IntoView {
    let app = use_app();
    let picking = RwSignal::new(false);
    let shown_key = key.clone();
    let ids = Memo::new(move |_| linked(value_of(state, &shown_key)));
    let set = Callback::new(move |next: Vec<PageId>| {
        let value = stored(next, many);
        let key = key.clone();
        state.edit(app, false, move |meta| put(meta, key, value));
    });
    let pick = Callback::new(move |id: PageId| {
        let mut next = if many {
            ids.get_untracked()
        } else {
            Vec::new()
        };
        if !next.contains(&id) {
            next.push(id);
        }
        set.run(next);
        picking.set(false);
    });
    let remove = Callback::new(move |id: PageId| {
        set.run(
            ids.get_untracked()
                .into_iter()
                .filter(|linked| *linked != id)
                .collect(),
        );
    });
    let noun = noun(kind.as_ref());
    let can_add = move || !picking.get() && (many || ids.with(Vec::is_empty));
    view! {
        <div class="wa-sheet-field" class:wa-sheet-field--wide=many>
            <span class="wa-sheet-field__label">{label}</span>
            <div class="wa-sheet-pills">
                <For each=move || ids.get() key=|id| *id children=move |id| view! { <Pill id=id remove=remove /> } />
                <Show when=can_add>
                    <button type="button" class="wa-chip wa-chip--assist wa-sheet-add" on:click=move |_| picking.set(true)>
                        <Icon name="add_link" />
                        "Add"
                    </button>
                </Show>
                <Show when=move || picking.get()>
                    <Picker kind=kind.clone() skip=ids noun=noun.clone() pick=pick open=picking />
                </Show>
            </div>
        </div>
    }
}

/// One linked page: tap to open it, × to remove the link.
#[component]
fn Pill(id: PageId, remove: Callback<PageId>) -> impl IntoView {
    let app = use_app();
    let entry = Memo::new(move |_| {
        app.titles.with(|titles| {
            let entry = titles.iter().find(|entry| entry.id == id)?;
            Some((shown_title(&entry.title), kind_icon(entry.kind.as_str())))
        })
    });
    let title = move || {
        entry
            .get()
            .map_or_else(|| "Missing page".to_owned(), |(title, _)| title)
    };
    let icon = move || entry.get().map_or("sticky_note_2", |(_, icon)| icon);
    view! {
        <span class="wa-chip wa-chip--assist wa-sheet-pill" class:wa-sheet-pill--missing=move || entry.with(Option::is_none)>
            <a class="wa-sheet-pill__link" href=format!("/page/{id}")>
                <Icon name=icon />
                <span class="wa-sheet-pill__title">{title}</span>
            </a>
            <button
                type="button"
                class="wa-sheet-pill__remove"
                aria-label="Remove link"
                title="Remove link"
                on:click=move |_| remove.run(id)
            >
                <Icon name="close" />
            </button>
        </span>
    }
}

/// Finds a page to link as the writer types. Also picks the other page of a relationship.
#[component]
pub fn Picker(
    /// The kind pages must have, if any.
    kind: Option<KindKey>,
    /// Pages not to offer.
    skip: Memo<Vec<PageId>>,
    /// What it looks for, such as "place" or "page".
    noun: String,
    /// Takes the chosen page.
    pick: Callback<PageId>,
    /// Shown while true; Escape or leaving it sets it to false.
    open: RwSignal<bool>,
) -> impl IntoView {
    let app = use_app();
    let query = RwSignal::new(String::new());
    let root = NodeRef::<html::Div>::new();
    let input = NodeRef::<html::Input>::new();
    input.on_load(|el| {
        let _focused: Result<(), JsValue> = el.focus();
    });
    let hits = Memo::new(move |_| {
        let needle = query.get();
        let skipped = skip.get();
        app.titles
            .with(|titles| suggestions(titles, &needle, kind.as_ref(), &skipped))
    });
    let keys = move |event: KeyboardEvent| keys(&event, hits, pick, open);
    let leave = move |event: FocusEvent| {
        let target = event.related_target();
        let inside = root.get_untracked().is_some_and(|root| {
            root.contains(target.as_ref().and_then(|target| target.dyn_ref::<Node>()))
        });
        if !inside {
            open.set(false);
        }
    };
    let options = move || {
        hits.get()
            .into_iter()
            .map(|hit| option(&hit, pick))
            .collect_view()
    };
    let label = format!("Find a {noun} to link");
    let mut placeholder = noun;
    placeholder.insert_str(0, "Find a ");
    view! {
        <div class="wa-picker" node_ref=root on:focusout=leave on:keydown=keys>
            <input
                class="wa-picker__input"
                node_ref=input
                placeholder=placeholder
                aria-label=label
                autocomplete="off"
                bind:value=query
            />
            <div class="wa-picker__list" role="listbox">
                {options}
                <Show when=move || hits.with(Vec::is_empty)>
                    <p class="wa-picker__empty">"No page by that name"</p>
                </Show>
            </div>
        </div>
    }
}

/// Escape closes the picker; Enter takes the first page found.
fn keys(
    event: &KeyboardEvent,
    hits: Memo<Vec<TitleEntry>>,
    pick: Callback<PageId>,
    open: RwSignal<bool>,
) {
    match event.key().as_str() {
        "Escape" => {
            event.prevent_default();
            open.set(false);
        },
        "Enter" => {
            event.prevent_default();
            if let Some(first) = hits.with_untracked(|hits| hits.first().map(|hit| hit.id)) {
                pick.run(first);
            }
        },
        _ => {},
    }
}

/// One page the picker offers.
fn option(hit: &TitleEntry, pick: Callback<PageId>) -> impl IntoView + use<> {
    let id = hit.id;
    view! {
        <button type="button" role="option" class="wa-picker__option"
            on:pointerdown=|event: PointerEvent| event.prevent_default() on:click=move |_| pick.run(id)>
            <Icon name=kind_icon(hit.kind.as_str()) />
            <span class="wa-picker__title">{shown_title(&hit.title)}</span>
        </button>
    }
}
