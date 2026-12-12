//! The reading view: `/read?from=<id>`, or the whole manuscript without `from`.
//!
//! The text is paginated in the editor's typeface, read-only. Select a passage to mark it;
//! tap a mark to change it. Arrow keys, swipes and the buttons turn pages.

pub mod dialog;
pub mod emphasis;
pub mod kinds;
pub mod pager;
pub mod select;
pub mod text;
mod view;

#[cfg(test)]
mod tests;

use leptos::ev;
use leptos::prelude::{
    AddAnyAttr, AriaAttributes, Callback, ClassAttribute, ElementChild, Get, GetUntracked,
    IntoView, LocalStorage, NodeRefAttribute, OnAttribute, RwSignal, Set, Show, StoredValue,
    UpdateValue, With, WithUntracked, component, document, on_cleanup, view, window_event_listener,
};
use leptos::task::spawn_local;
use leptos_router::hooks::use_location;
use wa_api::{ReadPage, ReadPages};
use wasm_bindgen::JsCast as _;
use wasm_bindgen::closure::Closure;

use self::dialog::{MarkDialog, Target};
use self::pager::Pager;
use self::select::Selected;
use super::PaneBody;
use super::page::page_id;
use super::search::kit::param;
use crate::components::{Button, ButtonStyle, IconButton, TopBar};
use crate::state::{AppState, use_app};

/// The reading view.
#[component]
pub fn ReadScreen() -> impl IntoView {
    let app = use_app();
    let search = use_location().search.get_untracked();
    let root = param(&search, "from").and_then(|raw| page_id(&raw));
    let pager = Pager::new(root.map_or_else(|| "all".to_owned(), |id| id.to_string()));
    let texts = RwSignal::new(None::<Vec<ReadPage>>);
    let chosen = RwSignal::new(None::<Selected>);
    let target = RwSignal::new(None::<Target>);
    let reload = Callback::new(move |()| load(app, root, texts, pager));
    load(app, root, texts, pager);
    listen(pager, chosen, target);
    view::preview(&search, texts, target);
    let title = move || texts.with(|list| view::title(root, list.as_deref()));
    let mark = move |_| {
        let Some(picked) = chosen.get_untracked() else {
            return;
        };
        let quote = texts.with_untracked(|list| view::quote(list.as_deref(), &picked));
        select::clear();
        chosen.set(None);
        target.set(Some(Target::New(picked, quote)));
    };
    let back = root.map_or_else(|| "/binder".to_owned(), |id| format!("/page/{id}"));
    view! {
        <TopBar title=title overline="Reading" back=back>
            <IconButton icon="format_list_bulleted" label="Revision queue" href="/marks" />
        </TopBar>
        <PaneBody class="wa-read-body">
            <div
                class="wa-read"
                on:touchstart=move |event: ev::TouchEvent| view::touch_start(&event)
                on:touchend=move |event: ev::TouchEvent| view::touch_end(&event, pager)
                on:click=move |event: ev::MouseEvent| view::open_mark(&event, texts, target)
            >
                <div class="wa-read__flow" node_ref=pager.node>
                    {move || texts.get().map(|list| view::flow(app, &list))}
                </div>
            </div>
            <Turns pager=pager />
            <Show when=move || chosen.with(Option::is_some)>
                <Button variant=ButtonStyle::Filled icon="format_quote" class="wa-read__mark-btn" on:click=mark>
                    "Mark"
                </Button>
            </Show>
        </PaneBody>
        <MarkDialog target=target on_done=reload />
    }
}

/// The buttons turning pages, and where the reader is.
#[component]
fn Turns(pager: Pager) -> impl IntoView {
    view! {
        <nav class="wa-read__foot" aria-label="Pages">
            <IconButton icon="chevron_right" label="Previous page" class="wa-read__prev" on:click=move |_| pager.turn(false) />
            <span class="wa-read__count" aria-live="polite">{move || pager.label()}</span>
            <IconButton icon="chevron_right" label="Next page" on:click=move |_| pager.turn(true) />
        </nav>
    }
}

/// Loads the pages to read, then counts the reader's pages once they are laid out.
fn load(
    app: AppState,
    root: Option<wa_domain::PageId>,
    texts: RwSignal<Option<Vec<ReadPage>>>,
    pager: Pager,
) {
    spawn_local(async move {
        match app.call(&ReadPages { root }).await {
            Ok(list) => {
                texts.set(Some(list));
                view::after_layout(pager);
            },
            Err(error) => app.toasts.error(&error),
        }
    });
}

/// Follows the selection, the window's size and the keys turning pages.
fn listen(pager: Pager, chosen: RwSignal<Option<Selected>>, target: RwSignal<Option<Target>>) {
    watch_selection(pager, chosen);
    turn_with_keys(pager, target);
}

/// Keeps `chosen` in step with the selection in the reader.
fn watch_selection(pager: Pager, chosen: RwSignal<Option<Selected>>) {
    let changed = Closure::<dyn FnMut()>::new(move || {
        let picked = pager
            .node
            .get_untracked()
            .and_then(|flow| select::selected(&flow));
        if chosen.get_untracked() != picked {
            chosen.set(picked);
        }
    });
    let added = document()
        .add_event_listener_with_callback("selectionchange", changed.as_ref().unchecked_ref());
    let held: StoredValue<_, LocalStorage> = StoredValue::new_local(added.ok().map(|()| changed));
    let resized = window_event_listener(ev::resize, move |_| pager.measure());
    on_cleanup(move || {
        if let Some(listener) = held.try_update_value(Option::take).flatten() {
            let _removed = document().remove_event_listener_with_callback(
                "selectionchange",
                listener.as_ref().unchecked_ref(),
            );
        }
        resized.remove();
    });
}

/// Arrow keys, Page Up/Down and space turn pages, unless a dialog is open.
fn turn_with_keys(pager: Pager, target: RwSignal<Option<Target>>) {
    let keys = window_event_listener(ev::keydown, move |event| {
        if target.get_untracked().is_some()
            || event.alt_key()
            || event.ctrl_key()
            || event.meta_key()
        {
            return;
        }
        let forward = match event.key().as_str() {
            "ArrowRight" | "PageDown" | " " => true,
            "ArrowLeft" | "PageUp" => false,
            _ => return,
        };
        event.prevent_default();
        pager.turn(forward);
    });
    on_cleanup(move || keys.remove());
}
