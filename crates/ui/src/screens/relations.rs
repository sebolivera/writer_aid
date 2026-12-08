//! `/relationships`: every page that has relationships, characters first, each listing
//! what the other pages are to it. Reached from the wiki; changes happen on a page's details.

use leptos::either::EitherOf3;
use leptos::prelude::{
    AriaAttributes, ClassAttribute, CollectView, Effect, ElementChild, Get, IntoAny, IntoView,
    RwSignal, Set, component, view,
};
use leptos::task::spawn_local;
use wa_api::{AllRelations, RelationGroup, RelationRow};
use wa_domain::builtin;

use super::PaneBody;
use super::page::changes;
use super::page::details::relations::{leading, supporting};
use super::page::text::{initials, kind_icon, shown_title};
use crate::components::{EmptyState, Icon, ListItem, TopBar};
use crate::state::{AppState, use_app};

/// The relationships screen.
#[component]
pub fn RelationsScreen() -> impl IntoView {
    let app = use_app();
    let groups = RwSignal::new(None::<Vec<RelationGroup>>);
    Effect::new(move |_| {
        changes::track_relations();
        changes::track();
        load(app, groups);
    });
    let body = move || match groups.get() {
        None => EitherOf3::A(view! { <p class="wa-relations-list__count">"Opening…"</p> }),
        Some(list) if list.is_empty() => EitherOf3::B(view! {
            <EmptyState
                icon="account_tree"
                title="No relationships yet"
                body="Open a character, then Details › Relationships › Add."
            />
        }),
        Some(list) => EitherOf3::C(list.into_iter().map(group).collect_view()),
    };
    view! {
        <TopBar title="Relationships" back="/wiki" />
        <PaneBody>
            <div class="wa-relations-list">{body}</div>
        </PaneBody>
    }
}

/// One page and what the others are to it.
fn group(group: RelationGroup) -> impl IntoView {
    let title = shown_title(&group.title);
    let face = if group.kind.as_str() == builtin::CHARACTER {
        view! { <span class="wa-avatar wa-relations__avatar" aria-hidden="true">{initials(&title)}</span> }
            .into_any()
    } else {
        view! { <Icon name=kind_icon(group.kind.as_str()) /> }.into_any()
    };
    view! {
        <section class="wa-relations-group">
            <a class="wa-relations-group__head" href=format!("/page/{}", group.page)>
                {face}
                <h2 class="wa-relations-group__title">{title}</h2>
            </a>
            <div class="wa-list wa-list--inset">
                {group.rows.into_iter().map(row).collect_view()}
            </div>
        </section>
    }
}

fn row(row: RelationRow) -> impl IntoView {
    let headline = if row.title.is_empty() {
        "Missing page".to_owned()
    } else {
        shown_title(&row.title)
    };
    let face = headline.clone();
    let href = format!("/page/{}", row.other);
    let text = supporting(&row);
    view! {
        <ListItem headline=headline supporting=text href=href leading=move || leading(&row, &face) />
    }
}

fn load(app: AppState, groups: RwSignal<Option<Vec<RelationGroup>>>) {
    spawn_local(async move {
        match app.call(&AllRelations).await {
            Ok(found) => groups.set(Some(found)),
            Err(error) => app.toasts.error(&error),
        }
    });
}
