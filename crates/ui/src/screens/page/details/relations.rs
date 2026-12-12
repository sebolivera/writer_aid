//! The page's relationships, both ways: "Iris — sister of" on Maren's page. Add, change
//! or remove one in a dialog (`editor`); the form's rules live in `form`.

pub mod editor;
pub mod form;

use leptos::prelude::{
    AddAnyAttr, AriaAttributes, ClassAttribute, CollectView, Effect, ElementChild, Get,
    GetUntracked, IntoAny, IntoView, RwSignal, Set, Show, With, component, view,
};
use leptos::task::spawn_local;
use wa_api::{ListRelations, RelationRow};
use wa_domain::{PageId, builtin};

use self::editor::Editor;
use self::form::Form;
use super::super::changes;
use super::super::session::PageState;
use super::super::text::{initials, kind_icon, shown_title};
use crate::components::{Button, ButtonStyle, Icon, IconButton};
use crate::state::{AppState, use_app};

/// The relationships section.
#[component]
pub fn Relationships(
    /// The page on screen.
    state: PageState,
) -> impl IntoView {
    let app = use_app();
    let list = RwSignal::new(Vec::<RelationRow>::new());
    let form = RwSignal::new(Form::default());
    let open = RwSignal::new(false);
    Effect::new(move |_| {
        changes::track_relations();
        load(app, state.id.get(), list);
    });
    let add = move |_| {
        if let Some(page) = state.id.get_untracked() {
            form.set(Form::new(page));
            open.set(true);
        }
    };
    let rows = move || {
        let page = state.id.get()?;
        let rows = list.get().into_iter();
        Some(
            rows.map(|row| relation_row(page, row, form, open))
                .collect_view(),
        )
    };
    view! {
        <section class="wa-details__section wa-relations">
            <div class="wa-details__head">
                <h3 class="wa-details__title">"Relationships"</h3>
                <Button variant=ButtonStyle::Text icon="add" on:click=add>"Add"</Button>
            </div>
            <Show
                when=move || list.with(|list| !list.is_empty())
                fallback=|| view! { <p class="wa-details__empty">"None yet. Add who this page is to others."</p> }
            >
                <div class="wa-list">{rows}</div>
            </Show>
            <Editor open=open form=form />
        </section>
    }
}

/// One relationship: the other page, what it is to this one, the note; a pencil to edit.
pub fn relation_row(
    page: PageId,
    row: RelationRow,
    form: RwSignal<Form>,
    open: RwSignal<bool>,
) -> impl IntoView {
    let headline = if row.title.is_empty() {
        "Missing page".to_owned()
    } else {
        shown_title(&row.title)
    };
    let supporting = supporting(&row);
    let leading = leading(&row, &headline);
    let href = format!("/page/{}", row.other);
    let edit = move |_| {
        form.set(Form::edit(page, &row));
        open.set(true);
    };
    view! {
        <div class="wa-list-item wa-relations__row">
            <a class="wa-relations__link" href=href>
                <span class="wa-list-item__leading">{leading}</span>
                <span class="wa-list-item__text">
                    <span class="wa-list-item__headline">{headline}</span>
                    <span class="wa-list-item__supporting">{supporting}</span>
                </span>
            </a>
            <IconButton icon="edit" label="Change this relationship" on:click=edit />
        </div>
    }
}

/// What the other page is, the note, and whether sync kept it from a conflict.
pub fn supporting(row: &RelationRow) -> String {
    let mut text = row.role.clone();
    if !row.draft.note.trim().is_empty() {
        text = format!("{text} · {}", row.draft.note.trim());
    }
    if row.conflict {
        text = format!("{text} · conflict copy");
    }
    text
}

/// Initials for a character, else the kind's icon.
pub fn leading(row: &RelationRow, title: &str) -> impl IntoView + use<> {
    let kind = row
        .kind
        .as_ref()
        .map_or("", |kind| kind.as_str())
        .to_owned();
    if kind == builtin::CHARACTER {
        view! { <span class="wa-avatar wa-relations__avatar" aria-hidden="true">{initials(title)}</span> }
            .into_any()
    } else {
        view! { <Icon name=kind_icon(&kind) /> }.into_any()
    }
}

fn load(app: AppState, page: Option<PageId>, list: RwSignal<Vec<RelationRow>>) {
    let Some(page) = page else {
        list.set(Vec::new());
        return;
    };
    spawn_local(async move {
        if let Ok(found) = app.call(&ListRelations { page }).await {
            list.set(found);
        }
    });
}
