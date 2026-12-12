//! `read.pages` and `mark.list`: what the reading view shows, and the revision queue.

use std::collections::BTreeMap;

use wa_api::{ApiError, MarkRow, ReadPage, TreeNode};
use wa_domain::{Mark, MarkRecord, Page, PageId, builtin};

use super::marks::spans;
use crate::state::State;
use crate::text::title_key;
use crate::tree;

/// `root` and the manuscript pages under it in binder order, or the whole manuscript.
pub(crate) fn pages(state: &State, root: Option<PageId>) -> Result<Vec<ReadPage>, ApiError> {
    let binder = tree::binder(state);
    let mut ids = Vec::new();
    match root {
        None => tree::flatten(&binder, &mut ids),
        Some(root) => {
            state.live(root)?;
            match find(&binder, root) {
                Some(node) => tree::flatten(core::slice::from_ref(node), &mut ids),
                None => ids.push(root),
            }
        },
    }
    ids.into_iter()
        .map(|id| {
            let page = state.page(id)?;
            Ok(ReadPage {
                id,
                title: page.meta.title.clone(),
                kind: page.meta.kind.clone(),
                body: page.body.clone(),
                marks: spans(state, id)?,
            })
        })
        .collect()
}

fn find(nodes: &[TreeNode], id: PageId) -> Option<&TreeNode> {
    nodes.iter().find_map(|node| {
        if node.page.id == id {
            Some(node)
        } else {
            find(&node.children, id)
        }
    })
}

/// Every mark on a page outside the trash, in manuscript order, then other pages by title;
/// last, the kept versions whose page is gone (they are never swept, ADR 0019).
pub(crate) fn queue(state: &State) -> Vec<MarkRow> {
    let mut order = Vec::new();
    tree::flatten(&tree::binder(state), &mut order);
    let places: BTreeMap<PageId, usize> = order.into_iter().zip(0..).collect();
    let mut rows: Vec<(usize, (String, PageId), MarkRow)> = state
        .marks
        .values()
        .filter_map(|record| match record {
            MarkRecord::Live(mark) => listed(state, &places, mark),
            MarkRecord::Gone(_) => None,
        })
        .collect();
    rows.sort_by(|a, b| {
        let at = |row: &MarkRow| (row.at.is_none(), row.at, row.created, row.id);
        (a.0, &a.1)
            .cmp(&(b.0, &b.1))
            .then_with(|| at(&a.2).cmp(&at(&b.2)))
    });
    rows.into_iter().map(|(_, _, row)| row).collect()
}

/// How many versions sync kept as other marks wait for the writer: not done, and not on a
/// page in the trash. Counted with the conflict copies.
pub(crate) fn open_conflicts(state: &State) -> usize {
    let places = BTreeMap::new();
    let waiting = |record: &&MarkRecord| match record {
        MarkRecord::Live(mark) => {
            mark.conflict && mark.done.is_none() && listed(state, &places, mark).is_some()
        },
        MarkRecord::Gone(_) => false,
    };
    state.marks.values().filter(waiting).count()
}

/// The queue row of `mark`, with where it sorts; `None` if it is not listed.
fn listed(
    state: &State,
    places: &BTreeMap<PageId, usize>,
    mark: &Mark,
) -> Option<(usize, (String, PageId), MarkRow)> {
    let mut row = MarkRow {
        id: mark.id,
        kind: mark.kind,
        note: mark.note.clone(),
        quote: mark.anchor.quote.clone(),
        page: mark.page,
        page_title: String::new(),
        chapter: None,
        chapter_title: String::new(),
        at: None,
        done: mark.done,
        created: mark.created,
        conflict: mark.conflict,
        page_gone: true,
    };
    let Some(page) = state.pages.get(&mark.page) else {
        return mark
            .conflict
            .then(|| (usize::MAX, (String::new(), mark.page), row));
    };
    if is_trashed(state, page) {
        return None;
    }
    let chapter = chapter_of(state, page);
    row.page_title.clone_from(&page.meta.title);
    row.chapter = chapter.map(|it| it.id);
    row.chapter_title = chapter.map_or_else(String::new, |it| it.meta.title.clone());
    row.at = mark
        .anchor
        .locate(&page.body)
        .and_then(|at| u32::try_from(at.start).ok());
    row.page_gone = false;
    let place = places.get(&page.id).copied().unwrap_or(usize::MAX - 1);
    Some((place, title_key(page), row))
}

/// Whether the page or one of its ancestors is in the trash.
fn is_trashed(state: &State, page: &Page) -> bool {
    page.meta.trashed.is_some()
        || tree::ancestors(state, page.id)
            .iter()
            .any(|above| above.meta.trashed.is_some())
}

/// The page itself if it is a chapter, else its nearest chapter above.
fn chapter_of<'a>(state: &'a State, page: &'a Page) -> Option<&'a Page> {
    let is_chapter = |it: &&Page| it.meta.kind.as_str() == builtin::CHAPTER;
    if is_chapter(&page) {
        return Some(page);
    }
    tree::ancestors(state, page.id)
        .into_iter()
        .rev()
        .find(is_chapter)
}
