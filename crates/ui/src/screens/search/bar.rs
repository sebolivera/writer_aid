//! The search field: a rounded bar with a search icon and a clear button. Put `on:keydown`
//! on the component to handle keys typed in it.

use leptos::html;
use leptos::prelude::{
    AddAnyAttr, AriaAttributes, BindAttribute, ClassAttribute, Effect, ElementChild, Get,
    GetUntracked, GlobalAttributes, IntoView, NodeRef, NodeRefAttribute, RwSignal, Set, TextProp,
    component, view,
};
use wasm_bindgen::JsValue;

use crate::components::{Icon, IconButton};

/// A search field kept in step with `query`.
#[component]
pub fn SearchBar(
    /// The text, kept in step both ways.
    query: RwSignal<String>,
    /// What the field finds, such as "Find a page"; also its placeholder.
    #[prop(into)]
    label: TextProp,
    /// The input's id, so a shortcut can focus it.
    #[prop(optional)]
    id: Option<&'static str>,
    /// Focus it when it appears, and when a dialog around it opens.
    #[prop(optional)]
    autofocus: bool,
) -> impl IntoView {
    let input = NodeRef::<html::Input>::new();
    if autofocus {
        Effect::new(move |_| {
            if let Some(field) = input.get() {
                let _focused: Result<(), JsValue> = field.focus();
            }
        });
    }
    let named = label.clone();
    let clear = move |_| {
        query.set(String::new());
        if let Some(field) = input.get_untracked() {
            let _focused: Result<(), JsValue> = field.focus();
        }
    };
    view! {
        <div class="wa-searchbar" role="search">
            <Icon name="search" class="wa-searchbar__icon" />
            <input
                class="wa-searchbar__input"
                type="search"
                id=id
                placeholder=move || label.get()
                aria-label=move || named.get()
                autocomplete="off"
                autocapitalize="off"
                spellcheck="false"
                enterkeyhint="go"
                autofocus=autofocus
                node_ref=input
                bind:value=query
            />
            {move || (!query.get().is_empty()).then(|| view! {
                <IconButton icon="close" label="Clear" class="wa-searchbar__clear" on:click=clear />
            })}
        </div>
    }
}
