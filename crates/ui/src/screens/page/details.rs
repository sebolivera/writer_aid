//! The page's details: synopsis, tags, aliases, relationships, the pages that mention it,
//! snapshots, and what kind of page it is. Expanded windows show them in the inspector, others in a sheet.

pub mod appearances;
pub mod lens;
pub mod mentions;
pub mod relations;
pub mod snapshots;
pub mod when;
pub mod words;

use leptos::prelude::{
    ClassAttribute, ElementChild, Get, IntoView, Memo, OnAttribute, PropAttribute, With, component,
    event_target_value, view,
};
use wa_domain::Behavior;

use self::lens::SceneLens;
use self::mentions::Mentions;
use self::relations::Relationships;
use self::snapshots::Snapshots;
use self::when::When;
use self::words::{WordList, Words};
use super::editor::EditorRef;
use super::session::PageState;
use super::text::{behavior, kind_icon, kind_name};
use crate::clock;
use crate::components::Icon;
use crate::layout::fold::FoldButton;
use crate::state::use_app;

/// Every details section, for the inspector or the details sheet.
#[component]
pub fn Details(
    /// The page on screen.
    state: PageState,
    /// Its editor, saved before snapshots.
    editor: EditorRef,
) -> impl IntoView {
    view! {
        <div class="wa-details">
            <Synopsis state=state />
            <When state=state />
            <SceneLens state=state />
            <section class="wa-details__section wa-details__words">
                <Words state=state list=WordList::Tags />
                <Words state=state list=WordList::Aliases />
            </section>
            <Relationships state=state />
            <Mentions state=state />
            <Snapshots state=state editor=editor />
            <About state=state />
        </div>
    }
}

/// The details as the inspector pane shows them.
#[component]
pub fn InspectorPane(
    /// The page on screen.
    state: PageState,
    /// Its editor.
    editor: EditorRef,
) -> impl IntoView {
    view! {
        <header class="wa-topbar">
            <h2 class="wa-topbar__title">"Details"</h2>
            <FoldButton />
        </header>
        <div class="wa-pane__body">
            <Details state=state editor=editor />
        </div>
    }
}

#[component]
fn Synopsis(state: PageState) -> impl IntoView {
    let app = use_app();
    let shown = Memo::new(move |_| state.meta.with(|meta| meta.synopsis.clone()));
    view! {
        <label class="wa-sheet-field wa-details__section">
            <span class="wa-sheet-field__label">"Synopsis"</span>
            <textarea
                class="wa-sheet-field__input"
                rows="2"
                placeholder="A line or two: what happens here"
                prop:value=move || shown.get()
                on:input=move |event| {
                    let text = event_target_value(&event);
                    state.edit(app, true, |meta| meta.synopsis = text);
                }
            ></textarea>
        </label>
    }
}

/// The kind of page and when it was made.
#[component]
fn About(state: PageState) -> impl IntoView {
    let about = Memo::new(move |_| {
        state.view.with(|view| {
            view.as_ref().map(|view| {
                let kind = view.page.meta.kind.to_string();
                let place = match behavior(view) {
                    Behavior::Manuscript => "in the binder",
                    Behavior::Bible => "in the wiki, with a sheet",
                    Behavior::Note => "a note in the wiki",
                    Behavior::Capture => "in the inbox",
                    Behavior::Template => "defines a kind of page",
                };
                let made = clock::ago(clock::now(), view.page.meta.created);
                (kind, place, made)
            })
        })
    });
    move || {
        about.get().map(|(kind, place, made)| {
            view! {
                <section class="wa-details__section wa-details__about">
                    <h3 class="wa-details__title">"About this page"</h3>
                    <p class="wa-details__fact">
                        <Icon name=kind_icon(&kind) />
                        {format!("{} · {place}", kind_name(&kind))}
                    </p>
                    <p class="wa-details__fact">
                        <Icon name="history" />
                        {format!("Created {made}")}
                    </p>
                </section>
            }
        })
    }
}
