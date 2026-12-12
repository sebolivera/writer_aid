//! Story dates in the binder: scenes left undated, and scenes dated before the scene
//! before them (unless tagged `flashback`).

use wa_api::{Finding, FindingKind};
use wa_domain::{Page, StoryMoment};

use super::{Scan, finding, is_flashback, is_scene, key};

/// Binder scenes without a story date, but only once some scene has one.
pub(super) fn undated(scan: &Scan<'_>) -> Vec<Finding> {
    if scan.dated_scenes().next().is_none() {
        return Vec::new();
    }
    scan.binder
        .iter()
        .filter(|page| is_scene(page) && page.meta.story_date.is_none())
        .map(|page| {
            finding(
                scan.state,
                FindingKind::Undated,
                page,
                key("undated", &[page.id]),
            )
        })
        .collect()
}

/// Dated scenes that start before the last scene not tagged `flashback`, in binder order.
/// A flashback is never flagged and never becomes "the scene before".
pub(super) fn out_of_order(scan: &Scan<'_>) -> Vec<Finding> {
    let mut found = Vec::new();
    let mut before: Option<(&Page, &StoryMoment)> = None;
    for page in scan.dated_scenes() {
        let Some(date) = &page.meta.story_date else {
            continue;
        };
        if is_flashback(page) {
            continue;
        }
        if let Some((previous, then)) = before
            && earlier(&date.start, then)
        {
            let mut finding = finding(
                scan.state,
                FindingKind::OutOfOrder,
                page,
                key("order", &[page.id, previous.id]),
            );
            finding.other = Some(scan.state.summary(previous));
            finding.when = date.start.name(&scan.calendar);
            finding.other_when = then.name(&scan.calendar);
            found.push(finding);
        }
        before = Some((page, &date.start));
    }
    found
}

/// Whether `moment` is surely before `then`: an earlier day, or the same day at an earlier
/// time of day when both have one (an untimed scene may happen at any hour).
fn earlier(moment: &StoryMoment, then: &StoryMoment) -> bool {
    let ((day, time), (then_day, then_time)) = (moment.order(), then.order());
    match (time, then_time) {
        _ if day != then_day => day < then_day,
        (Some(time), Some(then_time)) => time < then_time,
        _ => false,
    }
}
