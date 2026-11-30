//! Hooks the app calls around sync.

use wa_api::ApiError;
use wa_domain::{Page, PageId};

use crate::ctx::Ctx;
use crate::state::fresh;
use crate::tree;

/// Tag put on every conflict copy.
const CONFLICT_TAG: &str = "conflict";

/// Saves `theirs` as a new page next to the local original (or last under its parent).
pub(crate) fn conflict_copy(cx: &mut Ctx<'_>, theirs: Page) -> Result<PageId, ApiError> {
    let original = cx
        .state
        .pages
        .get(&theirs.id)
        .map(|page| (page.id, page.meta.parent));
    let parent = original.map_or(theirs.meta.parent, |(_, parent)| parent);
    if original.is_some() {
        tree::untie(cx, parent, None)?;
    }
    let rank = tree::rank_after(cx.state, parent, original.map(|(id, _)| id), None)?;
    let mut meta = theirs.meta;
    meta.title = format!("{} (conflict copy)", meta.title);
    meta.parent = parent;
    meta.rank = rank;
    meta.created = cx.now;
    meta.updated = cx.now;
    meta.trashed = None;
    if !meta.tags.iter().any(|tag| tag == CONFLICT_TAG) {
        meta.tags.push(CONFLICT_TAG.to_owned());
    }
    let id = fresh()?;
    cx.put_page(Page {
        id,
        meta,
        body: theirs.body,
    })?;
    Ok(id)
}
