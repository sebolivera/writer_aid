//! The name harvester (`/wiki/names`): recurring capitalised names without a page.
//!
//! Each comes with counts and examples. "Create page" makes a stub of
//! a chosen kind; "Ignore" hides a name until the vault locks (memory only: a name is the
//! writer's text, and device settings are plain files).

pub mod row;

use std::collections::BTreeSet;

use leptos::prelude::{
    ArcRwSignal, ClassAttribute, CollectView, Effect, ElementChild, Get, IntoView, RwSignal, Set,
    Show, Signal, Update, With, component, view,
};
use leptos::task::spawn_local;
use wa_api::{ApiError, HarvestNames, NameCandidate};
use wa_domain::{Behavior, KindKey};

use self::row::NameRow;
use super::state::use_groups;
use crate::components::{EmptyState, Segmented, TopBar};
use crate::screens::page::text::kind_name;
use crate::state::{AppState, use_app};

thread_local! {
    static IGNORED: ArcRwSignal<BTreeSet<String>> = ArcRwSignal::new(BTreeSet::new());
}

/// The address of the harvester.
pub const HREF: &str = "/wiki/names";

/// Fewest appearances the writer can ask for.
const MINIMUMS: [(u32, &str); 3] = [(2, "2+"), (3, "3+"), (5, "5+")];

/// Hides `name` from the harvester until the vault locks.
pub fn ignore(name: &str) {
    IGNORED.with(|set| set.update(|set| _ = set.insert(name.to_owned())));
}

/// Forgets the ignored names; called when the vault locks.
pub fn forget() {
    IGNORED.with(|set| {
        if set.with(|set| !set.is_empty()) {
            set.set(BTreeSet::new());
        }
    });
}

fn ignored() -> BTreeSet<String> {
    IGNORED.with(Get::get)
}

/// The candidates still to show: not ignored.
pub fn shown(found: &[NameCandidate], ignored: &BTreeSet<String>) -> Vec<NameCandidate> {
    found
        .iter()
        .filter(|name| !ignored.contains(&name.name))
        .cloned()
        .collect()
}

/// "12 times in 4 scenes".
pub fn counts(count: u32, scenes: u32) -> String {
    let times = if count == 1 {
        "once".to_owned()
    } else {
        format!("{count} times")
    };
    let scenes = if scenes == 1 {
        "1 scene".to_owned()
    } else {
        format!("{scenes} scenes")
    };
    format!("{times} in {scenes}")
}

/// The screen: a minimum count, then one row per name.
#[component]
pub fn NameHarvest() -> impl IntoView {
    let app = use_app();
    let min = RwSignal::new(3_u32);
    let found = RwSignal::new(None::<Vec<NameCandidate>>);
    let kinds = page_kinds(app);
    Effect::new(move |_| load(app, min.get(), found));
    let rows = move || {
        let list = found.with(|found| shown(found.as_deref().unwrap_or_default(), &ignored()));
        list.into_iter()
            .map(|name| view! { <NameRow name=name kinds=kinds /> })
            .collect_view()
    };
    let empty = move || {
        found.with(|found| {
            found
                .as_ref()
                .is_some_and(|f| shown(f, &ignored()).is_empty())
        })
    };
    view! {
        <TopBar title="Names to look at" overline="Wiki" back="/wiki" />
        <div class="wa-pane__body wa-names">
            <p class="wa-names__intro">
                "Capitalised names that come back in your scenes and have no page yet. Words that only start sentences, common words and the names of your pages are left out."
            </p>
            <div class="wa-names__min">
                <span class="wa-names__label">"Seen at least"</span>
                <Segmented label="Fewest times" options=MINIMUMS.to_vec() selected=min on_select=move |n| min.set(n) />
            </div>
            <Show when=empty>
                <EmptyState icon="person" title="No new names" body="Every name that comes back has a page, or was set aside." />
            </Show>
            <div class="wa-names__list">{rows}</div>
        </div>
    }
}

/// The kinds a harvested name can become, with their names.
fn page_kinds(app: AppState) -> Signal<Vec<(KindKey, String)>> {
    let groups = use_groups(app);
    Signal::derive(move || {
        groups.with(|groups| {
            groups
                .iter()
                .flatten()
                .filter(|group| matches!(group.behavior, Behavior::Bible | Behavior::Note))
                .map(|group| (group.kind.clone(), kind_name(group.kind.as_str())))
                .collect()
        })
    })
}

fn load(app: AppState, min: u32, found: RwSignal<Option<Vec<NameCandidate>>>) {
    spawn_local(async move {
        match app.call(&HarvestNames { min }).await {
            Ok(names) => found.set(Some(names)),
            Err(ApiError::Locked) => {},
            Err(error) => app.toasts.error(&error),
        }
    });
}

#[cfg(test)]
mod tests;
