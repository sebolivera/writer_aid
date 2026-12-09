//! `calendar.get`, `calendar.set`, `calendar.use`; the timeline and the lens live in `story/`.
//!
//! The calendar is a page of kind `calendar` holding `meta.calendar`, so it syncs, keeps
//! conflict copies and survives older builds like any page (ADR 0017).

mod lens;
mod timeline;

use wa_api::saving::CONFLICT_TAG;
use wa_api::{ApiError, CalendarView, OtherCalendar, SetCalendar};
use wa_domain::{Page, PageId, StoryCalendar, builtin};

pub(crate) use self::lens::lens;
pub(crate) use self::timeline::timeline;
use super::pages::save;
use crate::ctx::Ctx;
use crate::state::{State, blank_meta, fresh, invalid, kind_key};

/// Title of a new calendar page.
const TITLE: &str = "Story calendar";
/// Body of a new calendar page, for builds that show it as a note.
const BODY: &str = "This page holds the story calendar. Change it from the timeline: \
Timeline › Calendar. Please keep this page.";

/// Whether `page` is kept as another version (a conflict copy, an import, a restore).
fn is_version(page: &Page) -> bool {
    page.meta.tags.iter().any(|tag| tag == CONFLICT_TAG)
}

/// Whether `page` is a live page holding a calendar.
pub(crate) fn is_calendar(page: &Page) -> bool {
    page.meta.trashed.is_none()
        && page.meta.calendar.is_some()
        && page.meta.kind.as_str() == builtin::CALENDAR
}

/// Live calendar pages: the one in use (the oldest that is not another version, then the
/// lowest id), and the others. A page arriving later never takes over.
fn calendar_pages(state: &State) -> (Option<&Page>, Vec<&Page>) {
    let mut pages: Vec<&Page> = state
        .pages
        .values()
        .filter(|page| is_calendar(page))
        .collect();
    pages.sort_by_key(|page| (is_version(page), page.meta.created, page.id));
    match pages.first() {
        Some(first) if !is_version(first) => {
            let used = pages.remove(0);
            (Some(used), pages)
        },
        _ => (None, pages),
    }
}

/// The calendar dates are shown in: the one in use, or plain days.
pub(crate) fn calendar(state: &State) -> StoryCalendar {
    calendar_pages(state)
        .0
        .and_then(|page| page.meta.calendar.clone())
        .unwrap_or_default()
}

/// The calendar in use and the other versions, never promoted on their own.
pub(crate) fn get(state: &State) -> CalendarView {
    let (used, others) = calendar_pages(state);
    let others = others.iter().filter_map(|page| {
        Some(OtherCalendar {
            page: page.id,
            calendar: page.meta.calendar.clone()?,
        })
    });
    CalendarView {
        page: used.map(|page| page.id),
        calendar: calendar(state),
        others: others.collect(),
    }
}

/// Saves the calendar on the page in use, made when there is none. A version the writer did
/// not edit from (`base`) is kept as a conflict copy first, as `page.save_details` does.
pub(crate) fn set(cx: &mut Ctx<'_>, call: SetCalendar) -> Result<CalendarView, ApiError> {
    if let Some(problem) = call.calendar.problem() {
        return Err(invalid(problem));
    }
    let Some(id) = calendar_pages(cx.state).0.map(|page| page.id) else {
        let mut meta = blank_meta(kind_key(builtin::CALENDAR)?, TITLE.to_owned(), cx.now);
        meta.calendar = Some(call.calendar);
        let page = Page {
            id: fresh()?,
            meta,
            body: BODY.to_owned(),
            extra: wa_domain::Extra::new(),
        };
        cx.put_page(page)?;
        return Ok(get(cx.state));
    };
    let current = calendar(cx.state);
    if current != call.calendar {
        let seen = current == call.base;
        save(cx, id, seen, |page| {
            page.meta.calendar = Some(call.calendar);
        })?;
    }
    Ok(get(cx.state))
}

/// Puts another version in use, the writer's explicit choice. The calendar it replaces is
/// kept on that version's page, as another version; with none in use, the page itself is.
pub(crate) fn use_version(cx: &mut Ctx<'_>, page: PageId) -> Result<CalendarView, ApiError> {
    let (used, others) = calendar_pages(cx.state);
    let used = used.map(|used| (used.id, used.meta.calendar.clone()));
    let Some(chosen) = others.iter().find(|other| other.id == page) else {
        return Err(invalid("that calendar is not another version"));
    };
    let wanted = chosen.meta.calendar.clone();
    match used {
        Some((id, replaced)) => {
            save(cx, id, true, |current| current.meta.calendar = wanted)?;
            save(cx, page, true, |other| other.meta.calendar = replaced)?;
        },
        None => save(cx, page, true, |other| {
            other.meta.tags.retain(|tag| tag != CONFLICT_TAG);
        })?,
    }
    Ok(get(cx.state))
}

/// Keeps calendar pages among `ids` as other versions while another calendar could be in
/// use, so a restored page never displaces it.
pub(crate) fn demote(cx: &mut Ctx<'_>, ids: &[PageId]) -> Result<(), ApiError> {
    for &id in ids {
        let Some(page) = cx.state.pages.get(&id) else {
            continue;
        };
        if !is_calendar(page) || is_version(page) {
            continue;
        }
        let rival = cx
            .state
            .pages
            .values()
            .any(|other| other.id != id && is_calendar(other) && !is_version(other));
        if rival {
            save(cx, id, true, |kept| {
                kept.meta.tags.push(CONFLICT_TAG.to_owned());
            })?;
        }
    }
    Ok(())
}
