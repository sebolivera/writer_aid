//! The inbox (`/inbox`): captures waiting to be filed, newest first. Each one can be filed
//! into a page (added to its end, or kept as a note under it) or moved to the trash.

pub mod file;

use leptos::either::EitherOf3;
use leptos::prelude::{
    AddAnyAttr, Callable, Callback, ClassAttribute, CollectView, ElementChild, Get, IntoView,
    RwSignal, Set, component, view,
};
use leptos::task::spawn_local;
use wa_api::{ListInbox, PageSummary, RestorePage, TrashPage};
use wa_domain::PageId;

use self::file::FileInto;
use super::PaneBody;
use super::search::kit::{count, page_href};
use crate::clock;
use crate::components::{Button, ButtonStyle, EmptyState, IconButton, TopBar};
use crate::state::{AppState, use_app};

/// The inbox screen.
#[component]
pub fn Inbox() -> impl IntoView {
    let app = use_app();
    let captures = RwSignal::new(None::<Vec<PageSummary>>);
    let filing = RwSignal::new(None::<PageSummary>);
    let reload = Callback::new(move |()| load(app, captures));
    load(app, captures);
    let list = move || match captures.get() {
        None => EitherOf3::A(view! { <p class="wa-inbox__count">"Opening the inbox…"</p> }),
        Some(list) if list.is_empty() => EitherOf3::B(view! {
            <EmptyState icon="inbox" title="All filed" body="Captured lines wait here until you file them into a page.">
                <a class="wa-btn wa-btn--tonal" href="/capture">"Capture a line"</a>
            </EmptyState>
        }),
        Some(list) => EitherOf3::C(view! {
            <p class="wa-inbox__count">{format!("{} waiting, newest first", count(list.len(), "capture", "captures"))}</p>
            <div class="wa-inbox__list">
                {list.into_iter().map(|capture| item(app, capture, filing, reload)).collect_view()}
            </div>
        }),
    };
    view! {
        <TopBar title="Inbox" back="/">
            <IconButton icon="edit_note" label="Capture" href="/capture" />
        </TopBar>
        <PaneBody>
            <div class="wa-inbox">{list}</div>
        </PaneBody>
        <FileInto capture=filing on_done=reload />
    }
}

/// Loads the captures, and keeps the inbox badge in step.
fn load(app: AppState, captures: RwSignal<Option<Vec<PageSummary>>>) {
    spawn_local(async move {
        match app.call(&ListInbox).await {
            Ok(list) => {
                app.inbox_count
                    .set(u32::try_from(list.len()).unwrap_or(u32::MAX));
                captures.set(Some(list));
            },
            Err(error) => app.toasts.error(&error),
        }
    });
}

/// One capture: its first line (opens it), when it came in, File into… and Trash.
fn item(
    app: AppState,
    capture: PageSummary,
    filing: RwSignal<Option<PageSummary>>,
    reload: Callback<()>,
) -> impl IntoView {
    let id = capture.id;
    let meta = format!(
        "{} · {}",
        clock::ago(clock::now(), capture.updated),
        count(
            usize::try_from(capture.words).unwrap_or(usize::MAX),
            "word",
            "words"
        )
    );
    let title = capture.title.clone();
    let trash = move |_| {
        spawn_local(async move {
            match app.call(&TrashPage { id }).await {
                Ok(()) => {
                    reload.run(());
                    app.refresh_titles();
                    let undo = Callback::new(move |()| restore(app, id, reload));
                    app.toasts.with_action("Moved to the trash.", "Undo", undo);
                },
                Err(error) => app.toasts.error(&error),
            }
        });
    };
    view! {
        <article class="wa-inbox__item">
            <a class="wa-inbox__text" href=page_href(id)>
                <span class="wa-inbox__title">{title}</span>
                <span class="wa-inbox__meta">{meta}</span>
            </a>
            <div class="wa-inbox__actions">
                <Button variant=ButtonStyle::Tonal icon="folder" on:click=move |_| filing.set(Some(capture.clone()))>
                    "File into…"
                </Button>
                <IconButton icon="delete" label="Move to trash" on:click=trash />
            </div>
        </article>
    }
}

/// Takes a capture back out of the trash.
fn restore(app: AppState, id: PageId, reload: Callback<()>) {
    spawn_local(async move {
        match app.call(&RestorePage { id }).await {
            Ok(()) => {
                reload.run(());
                app.refresh_titles();
            },
            Err(error) => app.toasts.error(&error),
        }
    });
}
