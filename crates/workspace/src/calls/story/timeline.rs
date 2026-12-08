//! `timeline.list`: dated manuscript pages in story order, then scenes without a date.

use wa_api::{Timeline, TimelineEntry};
use wa_domain::{Page, StoryDate, builtin};

use super::calendar;
use crate::state::State;
use crate::tree;

/// The timeline: by start date, untimed before timed, then time of day, then binder order.
pub(crate) fn timeline(state: &State) -> Timeline {
    let calendar = calendar(state);
    let mut order = Vec::new();
    tree::flatten(&tree::binder(state), &mut order);
    let mut dated: Vec<(usize, &Page, &StoryDate)> = Vec::new();
    let mut undated = Vec::new();
    for (at, id) in order.iter().enumerate() {
        let Some(page) = state.pages.get(id) else {
            continue;
        };
        match &page.meta.story_date {
            Some(date) => dated.push((at, page, date)),
            None if page.meta.kind.as_str() == builtin::SCENE => {
                undated.push(state.summary(page));
            },
            None => {},
        }
    }
    dated.sort_by_key(|(at, _, date)| (date.start.order(), *at));
    let mut before: Option<i64> = None;
    let dated = dated
        .into_iter()
        .map(|(_, page, date)| {
            let gap = before.map(|day| date.start.day.saturating_sub(day));
            before = Some(date.start.day);
            TimelineEntry {
                page: state.summary(page),
                date: date.clone(),
                when: date.name(&calendar),
                gap,
            }
        })
        .collect();
    Timeline { dated, undated }
}
