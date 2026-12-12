//! `binder.tree`, `wiki.list`, `page.get`, `page.create`, `page.save_text`, `page.save_details`.

mod details;
mod rescue;
mod wiki;

use wa_api::{ApiError, CreatePage, Crumb, EditableMeta, PageView, SaveBody, SaveMeta, Saved};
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
        extra: wa_domain::Extra::new(),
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

/// Replaces the body; a gain in words counts for today on this device. A page that is
/// gone here keeps nothing: the text goes into a new page instead (`rescue.rs`).
///
/// If the page does not hold exactly `base`, the writer has not seen what it holds: that
/// is kept as a conflict copy first. "Today" uses the offset captured by `stats.week`.
/// Once the text is stored the save succeeded, even if the words could not be counted.
pub(crate) fn save_body(cx: &mut Ctx<'_>, call: SaveBody) -> Result<Saved, ApiError> {
    if !cx.state.pages.contains_key(&call.id) {
        return rescue::body(cx, call);
    }
    let SaveBody { id, body, base } = call;
    let current = cx.state.page(id)?;
    let before = cx.state.derived.words(id);
    if current.body == body {
        return Ok(Saved {
            words: before,
            updated: current.meta.updated,
            moved_to: None,
        });
    }
    let seen = current.body == base;
    save(cx, id, seen, |page| page.body = body)?;
    let after = cx.state.derived.words(id);
    let gained = after.saturating_sub(before);
    if gained > 0 {
        let _counted: Result<(), ApiError> = count_today(cx, gained);
    }
    Ok(Saved {
        words: after,
        updated: cx.now,
        moved_to: None,
    })
}

/// Changes a page. Unless its writer has `seen` what that replaces, the page is kept as a
/// copy first, and the new version does not claim to be built on it.
pub(crate) fn save(
    cx: &mut Ctx<'_>,
    id: PageId,
    seen: bool,
    change: impl FnOnce(&mut Page),
) -> Result<(), ApiError> {
    if !seen {
        hooks::keep_current(cx, id)?;
    }
    let mut page = cx.state.page(id)?.clone();
    change(&mut page);
    page.meta.updated = cx.now;
    if seen {
        cx.put_page(page)
    } else {
        cx.put_unrelated(page)
    }
}

fn count_today(cx: &mut Ctx<'_>, gained: u32) -> Result<(), ApiError> {
    let today = cx.now.day(cx.state.utc_offset.unwrap_or(0));
    cx.update_device(|device| {
        let words = device.days.entry(today).or_insert(0);
        *words = words.saturating_add(gained);
    })
}

/// Saves the details that differ between `base` and `meta`. If the page has a different
/// new value for one of them, the page is kept as a conflict copy first.
pub(crate) fn save_meta(cx: &mut Ctx<'_>, call: SaveMeta) -> Result<Saved, ApiError> {
    if !cx.state.pages.contains_key(&call.id) {
        return rescue::details(cx, call);
    }
    let SaveMeta { id, meta, base } = call;
    let page = cx.state.page(id)?;
    let words = cx.state.derived.words(id);
    let current = EditableMeta::of(&page.meta);
    let (merged, clash) = details::merge(&base, meta, &current);
    if merged == current {
        return Ok(Saved {
            words,
            updated: page.meta.updated,
            moved_to: None,
        });
    }
    save(cx, id, !clash, |changed| details::put(changed, merged))?;
    Ok(Saved {
        words,
        updated: cx.now,
        moved_to: None,
    })
}
