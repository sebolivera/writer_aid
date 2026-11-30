//! `inbox.capture`, `inbox.list` and `inbox.file`.

use wa_api::{ApiError, CreatePage, FileCapture, FileMode, PageSummary};
use wa_domain::{Behavior, Page, PageId, PageMeta, builtin};

use crate::calls::pages::new_page;
use crate::ctx::Ctx;
use crate::state::{State, invalid, kind_key};
use crate::text::capture_title;
use crate::tree;

/// Saves a capture; its first line, cut to 60 characters, becomes the title.
pub(crate) fn capture(cx: &mut Ctx<'_>, text: String) -> Result<PageId, ApiError> {
    let title = capture_title(&text).ok_or_else(|| invalid("a capture needs some text"))?;
    let call = CreatePage {
        kind: kind_key(builtin::CAPTURE)?,
        title,
        parent: None,
        after: None,
    };
    let mut page = new_page(cx.state, &call, cx.now)?;
    page.body = text;
    let id = page.id;
    cx.put_page(page)?;
    Ok(id)
}

/// Captures not in the trash, newest first.
pub(crate) fn list(state: &State) -> Vec<PageSummary> {
    let mut found: Vec<&Page> = state
        .pages
        .values()
        .filter(|page| page.meta.trashed.is_none())
        .filter(|page| state.behavior(&page.meta.kind) == Behavior::Capture)
        .collect();
    found.sort_by(|a, b| {
        b.meta
            .created
            .cmp(&a.meta.created)
            .then_with(|| b.id.cmp(&a.id))
    });
    found.into_iter().map(|page| state.summary(page)).collect()
}

/// Files a capture: appended to the target (then trashed), or turned into a note under it.
pub(crate) fn file(cx: &mut Ctx<'_>, call: &FileCapture) -> Result<(), ApiError> {
    let capture = cx.state.live(call.capture)?.clone();
    if cx.state.behavior(&capture.meta.kind) != Behavior::Capture {
        return Err(invalid("only captures can be filed"));
    }
    if call.target == call.capture {
        return Err(invalid("a capture cannot be filed into itself"));
    }
    cx.state.live(call.target)?;
    match call.mode {
        FileMode::Append => append(cx, capture, call.target),
        FileMode::AsChildNote => adopt(cx, capture, call.target),
    }
}

fn append(cx: &mut Ctx<'_>, capture: Page, target: PageId) -> Result<(), ApiError> {
    let page = cx.state.page(target)?;
    let body = if page.body.is_empty() {
        capture.body.clone()
    } else {
        format!("{}\n\n{}", page.body, capture.body)
    };
    let meta = PageMeta {
        updated: cx.now,
        ..page.meta.clone()
    };
    cx.put_page(Page {
        id: target,
        meta,
        body,
    })?;
    let done = PageMeta {
        trashed: Some(cx.now),
        updated: cx.now,
        ..capture.meta
    };
    cx.put_page(Page {
        id: capture.id,
        meta: done,
        body: capture.body,
    })
}

fn adopt(cx: &mut Ctx<'_>, capture: Page, target: PageId) -> Result<(), ApiError> {
    let rank = tree::rank_after(cx.state, Some(target), None, Some(capture.id))?;
    let meta = PageMeta {
        kind: kind_key(builtin::NOTE)?,
        parent: Some(target),
        rank,
        updated: cx.now,
        ..capture.meta
    };
    cx.put_page(Page {
        id: capture.id,
        meta,
        body: capture.body,
    })
}
