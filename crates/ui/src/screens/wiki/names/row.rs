//! One harvested name: counts, examples that open the scene at the spot, and its actions.

use leptos::prelude::{
    AddAnyAttr, ClassAttribute, CollectView, ElementChild, Get, GetValue, IntoView, RwSignal, Set,
    Show, Signal, StoredValue, With, component, view,
};
use leptos::task::spawn_local;
use wa_api::{CreatePage, NameCandidate, NameExample};
use wa_domain::{KindKey, PageId};

use super::{counts, ignore};
use crate::components::{Button, ButtonStyle, Chip};
use crate::screens::page::changes;
use crate::screens::page::text::shown_title;
use crate::screens::search::kit::{page_at, page_href};
use crate::state::{AppState, use_app};

/// A name with its counts, examples, "Create page" (then a kind) and "Ignore".
#[component]
pub fn NameRow(
    /// The name.
    name: NameCandidate,
    /// The kinds a page can be made of, with their names.
    kinds: Signal<Vec<(KindKey, String)>>,
) -> impl IntoView {
    let app = use_app();
    let picking = RwSignal::new(false);
    let made = RwSignal::new(None::<PageId>);
    let title = StoredValue::new(name.name.clone());
    let examples = name.examples.into_iter().map(example).collect_view();
    let choices = move || {
        kinds
            .get()
            .into_iter()
            .map(|(kind, label)| {
                view! {
                    <Chip on:click=move |_| create(app, kind.clone(), title.get_value(), made)>{label}</Chip>
                }
            })
            .collect_view()
    };
    view! {
        <article class="wa-names__row" class:wa-names__row--made=move || made.with(Option::is_some)>
            <header class="wa-names__head">
                <h2 class="wa-names__name">{name.name.clone()}</h2>
                <span class="wa-names__count">{counts(name.count, name.scenes)}</span>
            </header>
            <div class="wa-names__examples">{examples}</div>
            <Show
                when=move || made.with(Option::is_none)
                fallback=move || view! {
                    <div class="wa-names__actions">
                        <span class="wa-names__done">"Page created"</span>
                        <a class="wa-btn wa-btn--text" href=move || made.get().map(page_href)>"Open"</a>
                    </div>
                }
            >
                <div class="wa-names__actions">
                    <Show
                        when=move || picking.get()
                        fallback=move || view! {
                            <Button variant=ButtonStyle::Tonal icon="add" on:click=move |_| picking.set(true)>"Create page"</Button>
                        }
                    >
                        <span class="wa-names__label">"Make it a"</span>
                        <div class="wa-names__kinds">{choices}</div>
                    </Show>
                    <Button variant=ButtonStyle::Text icon="visibility_off" on:click=move |_| ignore(&title.get_value())>"Ignore"</Button>
                </div>
            </Show>
        </article>
    }
}

fn example(found: NameExample) -> impl IntoView {
    let NameExample {
        scene,
        title,
        at,
        excerpt,
    } = found;
    view! {
        <a class="wa-names__example" href=page_at(scene, at)>
            <span class="wa-names__scene">{shown_title(&title)}</span>
            <span class="wa-names__text">
                {excerpt.before}<mark class="wa-hit">{excerpt.found}</mark>{excerpt.after}
            </span>
        </a>
    }
}

/// Makes a stub page of `kind` titled `title`; the row then offers to open it.
fn create(app: AppState, kind: KindKey, title: String, made: RwSignal<Option<PageId>>) {
    let call = CreatePage {
        kind,
        title,
        parent: None,
        after: None,
    };
    spawn_local(async move {
        match app.call(&call).await {
            Ok(id) => {
                made.set(Some(id));
                changes::bump();
                app.refresh_titles();
            },
            Err(error) => app.toasts.error(&error),
        }
    });
}
