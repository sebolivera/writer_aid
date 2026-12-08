//! `calendar.get`, `calendar.set`; the timeline and the lens live in `story/`.
//!
//! The calendar is a page of kind `calendar` holding `meta.calendar`, so it syncs, keeps
//! conflict copies and survives older builds like any page (ADR 0017).

mod lens;
mod timeline;

use wa_api::saving::CONFLICT_TAG;
use wa_api::{ApiError, CalendarView, OtherCalendar, SetCalendar};
use wa_domain::{Page, StoryCalendar, builtin};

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

/// Live calendar pages, the one in use first: not a conflict copy, then the lowest id.
fn calendar_pages(state: &State) -> Vec<&Page> {
    let mut pages: Vec<&Page> = state
        .pages
        .values()
        .filter(|page| page.meta.trashed.is_none() && page.meta.calendar.is_some())
        .filter(|page| page.meta.kind.as_str() == builtin::CALENDAR)
        .collect();
    pages.sort_by_key(|page| {
        (
            page.meta.tags.iter().any(|tag| tag == CONFLICT_TAG),
            page.id,
        )
    });
    pages
}

/// The calendar dates are shown in: the one in use, or plain days.
pub(crate) fn calendar(state: &State) -> StoryCalendar {
    calendar_pages(state)
        .first()
        .and_then(|page| page.meta.calendar.clone())
        .unwrap_or_default()
}

/// The calendar in use and the other versions sync kept.
pub(crate) fn get(state: &State) -> CalendarView {
    let pages = calendar_pages(state);
    let mut versions = pages.iter().filter_map(|page| {
        let calendar = page.meta.calendar.clone()?;
        Some(OtherCalendar {
            page: page.id,
            calendar,
        })
    });
    let first = versions.next();
    CalendarView {
        page: first.as_ref().map(|used| used.page),
        calendar: first.map_or_else(StoryCalendar::default, |used| used.calendar),
        others: versions.collect(),
    }
}

/// Saves the calendar on its page, made on first use. A version the writer did not edit
/// from (`base`) is kept as a conflict copy first, as `page.save_details` does.
pub(crate) fn set(cx: &mut Ctx<'_>, call: SetCalendar) -> Result<CalendarView, ApiError> {
    if let Some(problem) = call.calendar.problem() {
        return Err(invalid(problem));
    }
    let used = calendar_pages(cx.state).first().map(|page| page.id);
    let Some(id) = used else {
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
