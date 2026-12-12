//! Hooks the app calls around sync.

use wa_api::ApiError;
use wa_api::saving::{CONFLICT_TAG, COPY_SUFFIX};
use wa_domain::{Mark, Page, PageId, PageMeta};

use crate::ctx::Ctx;
use crate::tree;

/// Makes sure the current version of page `id` is kept, before a save by a writer who has
/// not seen it. A copy counts only while it holds exactly that version, so a retry adds
/// nothing, and an edited or purged copy is followed by a new one.
pub(crate) fn keep_current(cx: &mut Ctx<'_>, id: PageId) -> Result<(), ApiError> {
    let current = cx.state.page(id)?.clone();
    for attempt in 0..=u32::MAX {
        let copy = cx.store.copy_id(id, attempt)?;
        let held = cx.state.pages.get(&copy);
        if held.is_some_and(|held| is_copy_of(held, &current)) {
            return Ok(());
        }
        if copy_once(cx, copy, current.clone())? {
            cx.state.copies.push(copy);
            return Ok(());
        }
    }
    Err(ApiError::Storage("no free id for a copy".to_owned()))
}

/// Whether `copy` still holds everything `version` says: its text and all its details.
/// Its place in the tree, its times, the trash and the tag `conflict` do not matter.
pub fn is_copy_of(copy: &Page, version: &Page) -> bool {
    let mut expected = PageMeta {
        title: copy_title(&version.meta.title),
        parent: copy.meta.parent,
        rank: copy.meta.rank.clone(),
        created: copy.meta.created,
        updated: copy.meta.updated,
        trashed: copy.meta.trashed,
        ..version.meta.clone()
    };
    let mut held = copy.meta.clone();
    for meta in [&mut expected, &mut held] {
        meta.tags.retain(|tag| tag != CONFLICT_TAG);
    }
    held == expected && copy.body == version.body && copy.extra == version.extra
}

/// Whether the mark `copy` still holds exactly the mark `version`, but for its id.
pub fn is_mark_copy_of(copy: &Mark, version: &Mark) -> bool {
    *copy
        == Mark {
            id: copy.id,
            conflict: copy.conflict,
            ..version.clone()
        }
}

fn copy_title(title: &str) -> String {
    format!("{title}{COPY_SUFFIX}")
}

/// Saves `theirs` as page `id` next to the original (or last under its parent); false,
/// writing nothing, if that id was used before, even by a copy that was purged since.
pub(crate) fn copy_once(cx: &mut Ctx<'_>, id: PageId, theirs: Page) -> Result<bool, ApiError> {
    if cx.state.pages.contains_key(&id) || cx.state.tombstones.contains_key(&id) {
        return Ok(false);
    }
    copy_as(cx, id, theirs)?;
    Ok(true)
}

fn copy_as(cx: &mut Ctx<'_>, id: PageId, theirs: Page) -> Result<(), ApiError> {
    let original = cx
        .state
        .pages
        .get(&theirs.id)
        .map(|page| (page.id, page.meta.parent));
    let parent = original.map_or(theirs.meta.parent, |(_, parent)| parent);
    if original.is_some() {
        tree::untie(cx, parent, None)?;
    }
    let rank = tree::rank_after(cx.state, parent, original.map(|(page, _)| page), None)?;
    let mut meta = theirs.meta;
    meta.title = copy_title(&meta.title);
    meta.parent = parent;
    meta.rank = rank;
    meta.created = cx.now;
    meta.updated = cx.now;
    meta.trashed = None;
    if !meta.tags.iter().any(|tag| tag == CONFLICT_TAG) {
        meta.tags.push(CONFLICT_TAG.to_owned());
    }
    cx.put_page(Page {
        id,
        meta,
        body: theirs.body,
        extra: theirs.extra,
    })
}
