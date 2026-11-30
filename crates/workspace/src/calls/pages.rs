//! `binder.tree`, `wiki.list`, `page.get`, `page.create`, `page.save_body`, `page.save_meta`.

mod wiki;

use wa_api::{ApiError, CreatePage, Crumb, EditableMeta, PageView, SaveBodySince, SaveMeta, Saved};
use wa_domain::{Page, PageId, PageMeta, Status, Timestamp, builtin};

pub(crate) use self::wiki::wiki;
use crate::backlinks;
use crate::ctx::Ctx;
use crate::hooks;
use crate::state::{State, blank_meta, fresh};
use crate::tree;

/// Everything the editor shows for one page.
pub(crate) fn get(state: &State, id: PageId) -> Result<PageView, ApiError> {
    let page = state.page(id)?;
    let crumbs = tree::ancestors(state, id)
        .into_iter()
        .map(|parent| Crumb {
            id: parent.id,
            title: parent.meta.title.clone(),
        })
        .collect();
    Ok(PageView {
        page: page.clone(),
        words: state.derived.words(id),
        template: state.spec(&page.meta.kind).cloned(),
        backlinks: backlinks::of(state, page),
        crumbs,
    })
}

/// A new page placed after `after` (or last) under `parent`, its body the kind's skeleton.
///
/// New scenes start with the status "idea".
pub(crate) fn new_page(state: &State, call: &CreatePage, now: Timestamp) -> Result<Page, ApiError> {
    if let Some(parent) = call.parent {
        state.live(parent)?;
    }
    let rank = tree::rank_after(state, call.parent, call.after, None)?;
    let body = state
        .template(&call.kind)
        .map_or_else(String::new, |template| template.body.clone());
    let status = (call.kind.as_str() == builtin::SCENE).then_some(Status::Idea);
    let meta = PageMeta {
        parent: call.parent,
        rank,
        status,
        ..blank_meta(call.kind.clone(), call.title.clone(), now)
    };
    Ok(Page {
        id: fresh()?,
        meta,
        body,
    })
}

/// Creates and saves a page.
pub(crate) fn create(cx: &mut Ctx<'_>, call: &CreatePage) -> Result<PageId, ApiError> {
    if call.after.is_some() {
        tree::untie(cx, call.parent, None)?;
    }
    let page = new_page(cx.state, call, cx.now)?;
    let id = page.id;
    cx.put_page(page)?;
    Ok(id)
}

/// Replaces the body; a gain in words counts for today on this device.
///
/// If sync replaced the page after `base`, that version is kept as a conflict copy first,
/// so neither side is lost. "Today" uses the offset captured by `stats.week`.
pub(crate) fn save_body(cx: &mut Ctx<'_>, call: SaveBodySince) -> Result<Saved, ApiError> {
    let SaveBodySince { id, body, base } = call;
    let current = cx.state.page(id)?.clone();
    let before = cx.state.derived.words(id);
    if current.body == body {
        return Ok(Saved {
            words: before,
            updated: current.meta.updated,
        });
    }
    let stale = base.is_some_and(|base| current.meta.updated > base);
    if stale && cx.state.synced.contains(&id) {
        hooks::conflict_copy(cx, current.clone())?;
    }
    let meta = PageMeta {
        updated: cx.now,
        ..current.meta
    };
    cx.put_page(Page { id, meta, body })?;
    let after = cx.state.derived.words(id);
    let gained = after.saturating_sub(before);
    if gained > 0 {
        count_today(cx, gained)?;
    }
    Ok(Saved {
        words: after,
        updated: cx.now,
    })
}

fn count_today(cx: &mut Ctx<'_>, gained: u32) -> Result<(), ApiError> {
    let today = cx.now.day(cx.state.utc_offset.unwrap_or(0));
    cx.update_device(|device| {
        let words = device.days.entry(today).or_insert(0);
        *words = words.saturating_add(gained);
    })
}

/// Replaces the metadata the writer edits directly.
pub(crate) fn save_meta(cx: &mut Ctx<'_>, call: SaveMeta) -> Result<Saved, ApiError> {
    let SaveMeta { id, meta } = call;
    let EditableMeta {
        title,
        status,
        synopsis,
        tags,
        aliases,
        fields,
    } = meta;
    let current = cx.state.page(id)?;
    let words = cx.state.derived.words(id);
    let mut changed = PageMeta {
        title,
        status,
        synopsis,
        tags,
        aliases,
        fields,
        ..current.meta.clone()
    };
    if changed == current.meta {
        return Ok(Saved {
            words,
            updated: changed.updated,
        });
    }
    changed.updated = cx.now;
    let body = current.body.clone();
    cx.put_page(Page {
        id,
        meta: changed,
        body,
    })?;
    Ok(Saved {
        words,
        updated: cx.now,
    })
}
