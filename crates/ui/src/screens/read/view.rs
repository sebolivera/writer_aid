//! Drawing the reading view's text, and its taps and swipes.

use std::cell::Cell;

use leptos::ev;
use leptos::prelude::{
    AnyView, AriaAttributes, ClassAttribute, CollectView, CustomAttribute, Effect, ElementChild,
    GetUntracked, IntoAny, IntoView, RwSignal, Set, With, WithUntracked, set_timeout, view,
};
use wa_api::{ReadPage, TitleEntry};
use wa_domain::{LinkTarget, MarkId, PageId, builtin};
use wasm_bindgen::JsCast as _;
use web_sys::Element;

use super::dialog::Target;
use super::kinds::kind_class;
use super::pager::Pager;
use super::select::{self, Selected};
use super::text::{Block, BlockKind, Piece, blocks};
use crate::screens::search::kit::param;
use crate::state::AppState;

/// A swipe is at least this many pixels sideways.
const SWIPE: i32 = 48;

thread_local! {
    /// Where the last touch started.
    static TOUCH: Cell<Option<(i32, i32)>> = const { Cell::new(None) };
}

/// Every page to read, one section each.
pub(super) fn flow(app: AppState, pages: &[ReadPage]) -> impl IntoView + use<> {
    let titles = app.titles.get_untracked();
    let single = pages.len() == 1;
    let mut after_title = true;
    pages
        .iter()
        .map(|page| {
            let is_scene = page.kind.as_str() == builtin::SCENE;
            let top = if !is_scene || single {
                view! { <h2 class="wa-read__title">{page.title.clone()}</h2> }.into_any()
            } else if after_title {
                ().into_any()
            } else {
                view! { <p class="wa-read__break" aria-hidden="true">"* * *"</p> }.into_any()
            };
            after_title = !is_scene;
            let title_of = |target: &LinkTarget| title_for(&titles, target);
            let body = blocks(&page.body, &page.marks, &title_of)
                .into_iter()
                .map(block)
                .collect_view();
            view! {
                <section class="wa-read__page" data-page=page.id.to_string()>{top}{body}</section>
            }
        })
        .collect_view()
}

fn title_for(titles: &[TitleEntry], target: &LinkTarget) -> Option<String> {
    let found = titles.iter().find(|entry| match target {
        LinkTarget::Page(id) => entry.id == *id,
        LinkTarget::Title(title) => {
            entry.title.eq_ignore_ascii_case(title)
                || entry
                    .aliases
                    .iter()
                    .any(|alias| alias.eq_ignore_ascii_case(title))
        },
    });
    found.map(|entry| entry.title.clone())
}

fn block(block: Block) -> AnyView {
    let pieces = block.pieces.into_iter().map(piece).collect_view();
    match block.kind {
        BlockKind::Para => view! { <p class="wa-read__p">{pieces}</p> }.into_any(),
        BlockKind::Heading(level) => {
            let class = format!("wa-read__h wa-read__h--{}", level.min(3));
            view! { <h3 class=class>{pieces}</h3> }.into_any()
        },
        BlockKind::Break => {
            view! { <p class="wa-read__break" aria-hidden="true">"* * *"</p> }.into_any()
        },
    }
}

fn piece(piece: Piece) -> impl IntoView {
    let mut class = String::from("wa-read__piece");
    for (on, name) in [
        (piece.look.italic, " wa-read__i"),
        (piece.look.bold, " wa-read__b"),
        (piece.atomic, " wa-read__link"),
    ] {
        if on {
            class.push_str(name);
        }
    }
    if let Some((_, kind)) = piece.mark {
        class.push_str(" wa-read__mark ");
        class.push_str(kind_class(kind));
    }
    view! {
        <span
            class=class
            data-at=piece.at.to_string()
            data-len=piece.len.to_string()
            data-atomic=piece.atomic.then_some("")
            data-mark=piece.mark.map(|(id, _)| id.to_string())
        >
            {piece.text}
        </span>
    }
}

/// The heading of a reading: its first page's title, or "Manuscript" for the whole book.
pub(super) fn title(root: Option<PageId>, pages: Option<&[ReadPage]>) -> String {
    match (root, pages) {
        (Some(_), Some([first, ..])) => first.title.clone(),
        _ => "Manuscript".to_owned(),
    }
}

/// The text of a selected passage.
pub(super) fn quote(pages: Option<&[ReadPage]>, picked: &Selected) -> String {
    let page = pages.and_then(|list| list.iter().find(|page| page.id == picked.page));
    let range = usize::try_from(picked.from)
        .ok()
        .zip(usize::try_from(picked.to).ok());
    page.zip(range)
        .and_then(|(page, (from, to))| page.body.get(from..to))
        .unwrap_or_default()
        .to_owned()
}

/// For screenshots: `?mark` opens the mark dialog on the first sentence, once loaded.
pub(super) fn preview(
    search: &str,
    texts: RwSignal<Option<Vec<ReadPage>>>,
    target: RwSignal<Option<Target>>,
) {
    if param(search, "mark").is_none() {
        return;
    }
    Effect::new(move |opened: Option<bool>| {
        if opened == Some(true) {
            return true;
        }
        let first = texts.with(|list| {
            let page = list
                .iter()
                .flatten()
                .find(|page| !page.body.trim().is_empty())?;
            let end = page.body.find('.').map_or(page.body.len(), |at| at + 1);
            let quote = page.body.get(..end)?.to_owned();
            let to = u32::try_from(end).ok()?;
            Some((
                Selected {
                    page: page.id,
                    from: 0,
                    to,
                },
                quote,
            ))
        });
        let Some((picked, quote)) = first else {
            return false;
        };
        target.set(Some(Target::New(picked, quote)));
        true
    });
}

/// Counts pages once the text is laid out, and again once fonts have settled.
pub(super) fn after_layout(pager: Pager) {
    for wait in [0, 400] {
        set_timeout(
            move || pager.measure(),
            core::time::Duration::from_millis(wait),
        );
    }
}

/// Remembers where a touch started.
pub(super) fn touch_start(event: &ev::TouchEvent) {
    let at = event
        .touches()
        .get(0)
        .map(|touch| (touch.client_x(), touch.client_y()));
    TOUCH.with(|touch| touch.set(at));
}

/// Turns a page after a sideways swipe, unless text is being selected.
pub(super) fn touch_end(event: &ev::TouchEvent, pager: Pager) {
    let started = TOUCH.with(Cell::take);
    let ended = event.changed_touches().get(0);
    let (Some((x, y)), Some(end)) = (started, ended) else {
        return;
    };
    let (dx, dy) = (end.client_x() - x, end.client_y() - y);
    if dx.abs() >= SWIPE && dx.abs() > dy.abs() * 2 && select::is_empty() {
        pager.turn(dx < 0);
    }
}

/// A tap on a mark opens it.
pub(super) fn open_mark(
    event: &ev::MouseEvent,
    pages: RwSignal<Option<Vec<ReadPage>>>,
    target: RwSignal<Option<Target>>,
) {
    if !select::is_empty() {
        return;
    }
    let hit = event.target().and_then(|it| it.dyn_into::<Element>().ok());
    let mark = hit.and_then(|it| it.closest("[data-mark]").ok().flatten());
    let Some(id) = mark.and_then(|it| it.get_attribute("data-mark")?.parse::<MarkId>().ok()) else {
        return;
    };
    let found = pages.with_untracked(|list| {
        let spans = list.iter().flatten().flat_map(|page| &page.marks);
        spans.into_iter().find(|span| span.id == id).cloned()
    });
    if let Some(span) = found {
        target.set(Some(Target::Existing(span)));
    }
}
