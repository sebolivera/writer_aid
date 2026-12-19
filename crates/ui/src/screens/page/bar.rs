//! The page's top bar: back, breadcrumb, editable title, status chip, sprint, words and
//! saving, the Draft | Edit switch, the details button and the overflow menu (children).

use leptos::ev::KeyboardEvent;
use leptos::html;
use leptos::prelude::{
    AddAnyAttr, AriaAttributes, Children, ClassAttribute, CollectView, Effect, ElementChild, Get,
    GetUntracked, GlobalAttributes, IntoAny, IntoView, Memo, NodeRef, NodeRefAttribute,
    OnAttribute, PropAttribute, RwSignal, Set, Show, With, WithUntracked, component,
    event_target_value, view,
};
use wa_api::PageView;
use wa_domain::Behavior;
use wasm_bindgen::JsValue;

use super::editor::EditorRef;
use super::hat::HatSwitch;
use super::saver::{self, SaveState};
use super::session::PageState;
use super::sprint::SprintChip;
use super::text::{behavior, kind_name, next_status, shown_title, status_class, words};
use crate::components::{IconButton, status_name};
use crate::state::use_app;

/// The bar above the page.
#[component]
pub fn PageBar(
    /// The page on screen.
    state: PageState,
    /// Its editor (Enter in the title moves there).
    editor: EditorRef,
    /// Opens the details sheet on compact and medium windows.
    info: RwSignal<bool>,
    /// The overflow menu.
    children: Children,
) -> impl IntoView {
    let manuscript = Memo::new(move |_| {
        state.view.with(|view| {
            view.as_ref()
                .is_some_and(|v| behavior(v) == Behavior::Manuscript)
        })
    });
    let back = move || {
        let href = if manuscript.get() { "/binder" } else { "/wiki" };
        view! { <IconButton icon="arrow_back" label="Back" href=href class="wa-topbar__back" /> }
    };
    view! {
        <header class="wa-topbar wa-page-bar">
            {back}
            <div class="wa-page-bar__head">
                <Crumbs state=state />
                <Title state=state editor=editor />
            </div>
            <div class="wa-topbar__actions wa-page-bar__actions">
                <Show when=move || manuscript.get()>
                    <StatusChip state=state />
                </Show>
                <span class="wa-page-bar__progress"><Progress state=state /></span>
                <HatSwitch />
                <IconButton
                    icon="article"
                    label="Page details"
                    class="wa-page-bar__info"
                    on:click=move |_| info.set(true)
                />
                {children()}
            </div>
        </header>
    }
}

/// The breadcrumb: ancestors for manuscript pages, the wiki and the kind for the others.
/// Compact windows keep the last step and add the words and the saving state.
#[component]
fn Crumbs(state: PageState) -> impl IntoView {
    let steps = Memo::new(move |_| {
        state
            .view
            .with(|view| view.as_ref().map_or_else(Vec::new, steps))
    });
    let items = move || {
        steps
            .get()
            .into_iter()
            .map(|(href, label)| match href {
                Some(href) => {
                    view! { <a class="wa-page-crumbs__item" href=href>{label}</a> }.into_any()
                },
                None => view! { <span class="wa-page-crumbs__item">{label}</span> }.into_any(),
            })
            .collect_view()
    };
    view! {
        <nav class="wa-page-crumbs" aria-label="Where this page is">
            {items}
            <span class="wa-page-crumbs__progress"><Progress state=state /></span>
        </nav>
    }
}

/// The steps of the breadcrumb: an optional address and a label each.
fn steps(view: &PageView) -> Vec<(Option<String>, String)> {
    if behavior(view) != Behavior::Manuscript {
        let kind = kind_name(view.page.meta.kind.as_str());
        return vec![(Some("/wiki".to_owned()), "Wiki".to_owned()), (None, kind)];
    }
    if view.crumbs.is_empty() {
        return vec![(Some("/binder".to_owned()), "Binder".to_owned())];
    }
    view.crumbs
        .iter()
        .map(|crumb| {
            (
                Some(format!("/page/{}", crumb.id)),
                shown_title(&crumb.title),
            )
        })
        .collect()
}

/// The editable title: saved after a pause; Enter goes to the text. An untitled page (a new
/// one) opens with the focus here.
#[component]
fn Title(state: PageState, editor: EditorRef) -> impl IntoView {
    let app = use_app();
    let title = Memo::new(move |_| state.meta.with(|meta| meta.title.clone()));
    let input = NodeRef::<html::Input>::new();
    Effect::new(move |_| {
        let untitled =
            state.id.get().is_some() && state.meta.with_untracked(|meta| meta.title.is_empty());
        if let (true, Some(field)) = (untitled, input.get_untracked()) {
            let _focused: Result<(), JsValue> = field.focus();
        }
    });
    let keys = move |event: KeyboardEvent| {
        if event.key() == "Enter" {
            event.prevent_default();
            state.flush(app, editor);
            editor.focus();
        }
    };
    view! {
        <input
            class="wa-page-bar__title"
            node_ref=input
            aria-label="Title"
            placeholder="Untitled"
            autocomplete="off"
            enterkeyhint="done"
            prop:value=move || title.get()
            on:input=move |event| {
                let text = event_target_value(&event);
                state.edit(app, true, |meta| meta.title = text);
            }
            on:blur=move |_| state.flush(app, editor)
            on:keydown=keys
        />
    }
}

/// The drafting status; a tap moves it on (idea, draft, revised, final, idea).
#[component]
fn StatusChip(state: PageState) -> impl IntoView {
    let app = use_app();
    let status = Memo::new(move |_| state.meta.with(|meta| meta.status));
    let name = move || status.get().map_or("No status", status_name);
    let cycle = move |_| {
        let next = next_status(status.get_untracked());
        state.edit(app, false, |meta| meta.status = Some(next));
    };
    view! {
        <button
            type="button"
            class="wa-chip wa-page-status"
            title="Tap for the next status"
            aria-label=move || format!("Status: {}. Tap for the next one.", name())
            on:click=cycle
        >
            <span class=move || status_class(status.get())></span>
            <span class="wa-page-status__label">{name}</span>
        </button>
    }
}

/// Words and whether everything is saved; a failed save offers a retry.
#[component]
fn Progress(state: PageState) -> impl IntoView {
    let app = use_app();
    let mark = move || {
        match saver::state() {
        SaveState::Saved => view! { <span class="wa-page-save wa-page-save--done">"Saved"</span> }.into_any(),
        SaveState::Saving => view! { <span class="wa-page-save">"Saving…"</span> }.into_any(),
        SaveState::Failed => view! {
            <button type="button" class="wa-page-save wa-page-save--failed" on:click=move |_| saver::retry(app)>
                "Not saved · Retry"
            </button>
        }
        .into_any(),
    }
    };
    view! {
        <SprintChip />
        <span class="wa-page-words">{move || words(state.words.get())}</span>
        {mark}
    }
}
