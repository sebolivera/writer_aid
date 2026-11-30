//! What the wiki's pane and screen share: the groups (reloaded when pages change), the
//! search text, and creating a page of a kind.

use std::rc::Rc;

use leptos::prelude::{
    ArcRwSignal, Effect, Get, LocalStorage, RwSignal, Set, StoredValue, Track, WithValue,
};
use leptos::task::spawn_local;
use leptos_router::NavigateOptions;
use leptos_router::hooks::use_navigate;
use wa_api::{ApiError, CreatePage, KindGroup, Wiki};
use wa_domain::{Behavior, KindKey};

use crate::screens::binder::actions::{self, Go};
use crate::screens::page::changes;
use crate::state::AppState;

thread_local! {
    static QUERY: ArcRwSignal<String> = ArcRwSignal::new(String::new());
}

/// The wiki search text (tracked).
pub fn query() -> String {
    QUERY.with(Get::get)
}

/// Replaces the wiki search text.
pub fn set_query(text: String) {
    QUERY.with(|query| query.set(text));
}

/// The wiki's groups, loaded now and again when pages change; captures are left out and
/// templates come last. `None` until the first answer.
pub fn use_groups(app: AppState) -> RwSignal<Option<Vec<KindGroup>>> {
    let groups = RwSignal::new(None);
    Effect::new(move |_| {
        changes::track();
        app.titles.track();
        spawn_local(async move {
            match app.call(&Wiki).await {
                Ok(mut found) => {
                    found.retain(|group| group.behavior != Behavior::Capture);
                    found.sort_by_key(|group| group.behavior == Behavior::Template);
                    groups.set(Some(found));
                },
                Err(ApiError::Locked) => {},
                Err(error) => app.toasts.error(&error),
            }
        });
    });
    groups
}

/// A way to create a page of a kind and open it, kept in the calling component.
pub fn use_create(app: AppState) -> impl Fn(KindKey) + Copy {
    let navigate = use_navigate();
    let go: StoredValue<Go, LocalStorage> = StoredValue::new_local(Rc::new(move |path: &str| {
        navigate(path, NavigateOptions::default());
    }));
    move |kind: KindKey| {
        let call = CreatePage {
            kind,
            title: String::new(),
            parent: None,
            after: None,
        };
        actions::create(app, call, go.with_value(Rc::clone));
    }
}

/// "New character" for the kind `character`.
pub fn new_label(kind: &KindKey) -> String {
    let name = crate::screens::page::text::kind_name(kind.as_str()).to_lowercase();
    if kind.as_str() == wa_domain::builtin::LORE {
        "New lore entry".to_owned()
    } else {
        format!("New {name}")
    }
}
