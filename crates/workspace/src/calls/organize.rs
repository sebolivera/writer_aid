//! `page.move`, `page.trash`, `page.restore`, `page.purge` and `pages.titles`.

use wa_api::{ApiError, MovePage, TitleEntry};
use wa_domain::{Page, PageId, PageMeta, Timestamp};

use crate::ctx::Ctx;
use crate::state::{State, invalid};
use crate::tree;

/// Moves a page under `parent`, right before `before` (last when `None`).
///
/// Refuses pages in the trash and moves that would put a page inside itself.
pub(crate) fn move_page(cx: &mut Ctx<'_>, call: &MovePage) -> Result<(), ApiError> {
    let page = cx.state.live(call.id)?.clone();
    if let Some(parent) = call.parent {
        cx.state.live(parent)?;
        if tree::is_within(cx.state, parent, call.id) {
            return Err(invalid("a page cannot move inside itself"));
        }
    }
    if call.before == Some(call.id) {
        return Err(invalid("a page cannot move before itself"));
    }
    if call.before.is_some() {
        tree::untie(cx, call.parent, Some(call.id))?;
    }
    let rank = tree::rank_before(cx.state, call.parent, call.before, Some(call.id))?;
    let meta = PageMeta {
        parent: call.parent,
        rank,
        updated: cx.now,
        ..page.meta
    };
    let moved = Page {
        id: call.id,
        meta,
        body: page.body,
    };
    cx.put_page(moved)
}

/// Moves a page and everything below it to the trash, all marked with the same time.
pub(crate) fn trash(cx: &mut Ctx<'_>, id: PageId) -> Result<(), ApiError> {
    cx.state.page(id)?;
    let now = cx.now;
    for member in tree::subtree(cx.state, id, |_| true) {
        if cx
            .state
            .pages
            .get(&member)
            .is_some_and(|page| page.meta.trashed.is_none())
        {
            set_trashed(cx, member, Some(now))?;
        }
    }
    Ok(())
}

/// Takes a page out of the trash, with the pages below it that were trashed together.
pub(crate) fn restore(cx: &mut Ctx<'_>, id: PageId) -> Result<(), ApiError> {
    let Some(when) = cx.state.page(id)?.meta.trashed else {
        return Ok(());
    };
    for member in tree::subtree(cx.state, id, |page| page.meta.trashed == Some(when)) {
        set_trashed(cx, member, None)?;
    }
    Ok(())
}

/// Deletes a trashed page for good, with the trashed pages below it; tombstones remain.
pub(crate) fn purge(cx: &mut Ctx<'_>, id: PageId) -> Result<(), ApiError> {
    if cx.state.page(id)?.meta.trashed.is_none() {
        return Err(invalid("only pages in the trash can be purged"));
    }
    for member in tree::subtree(cx.state, id, |page| page.meta.trashed.is_some()) {
        cx.purge(member)?;
    }
    Ok(())
}

/// Every page not in the trash, as a link target, in title order.
pub(crate) fn titles(state: &State) -> Vec<TitleEntry> {
    state.derived.titles().cloned().collect()
}

fn set_trashed(cx: &mut Ctx<'_>, id: PageId, trashed: Option<Timestamp>) -> Result<(), ApiError> {
    let Some(page) = cx.state.pages.get(&id) else {
        return Ok(());
    };
    let meta = PageMeta {
        trashed,
        updated: cx.now,
        ..page.meta.clone()
    };
    let changed = Page {
        id,
        meta,
        body: page.body.clone(),
    };
    cx.put_page(changed)
}
