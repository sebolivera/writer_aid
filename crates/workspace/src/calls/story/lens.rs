//! `timeline.lens`: what surrounds one page in story time.

use wa_api::{AgeAt, ApiError, Lens, Neighbor, TimelineEntry};
use wa_domain::{Behavior, PageId, StoryCalendar, StoryDate};

use super::{calendar, timeline};
use crate::backlinks::names;
use crate::state::State;
use crate::text::title_key;

/// The page's date, its neighbours on the timeline, and the ages of the dated story-bible
/// pages it links to. Only the date for a page off the timeline (a character); empty for a
/// page without a date.
pub(crate) fn lens(state: &State, id: PageId) -> Result<Lens, ApiError> {
    let page = state.page(id)?;
    let Some(date) = &page.meta.story_date else {
        return Ok(Lens::default());
    };
    let calendar = calendar(state);
    let line = timeline(state).dated;
    let when = Some(date.name(&calendar));
    let Some(at) = line.iter().position(|entry| entry.page.id == id) else {
        return Ok(Lens {
            when,
            ..Lens::default()
        });
    };
    let near = |step: isize| {
        let entry = line.get(at.checked_add_signed(step)?)?;
        Some(neighbor(entry, date))
    };
    Ok(Lens {
        when,
        previous: near(-1),
        next: near(1),
        ages: ages(state, id, date.start.day, &calendar),
    })
}

fn neighbor(entry: &TimelineEntry, date: &StoryDate) -> Neighbor {
    let days = entry.date.start.day.abs_diff(date.start.day);
    Neighbor {
        page: entry.page.clone(),
        when: entry.when.clone(),
        days: i64::try_from(days).unwrap_or(i64::MAX),
    }
}

/// Dated story-bible pages (characters…) that page `id` links to, by title.
fn ages(state: &State, id: PageId, day: i64, calendar: &StoryCalendar) -> Vec<AgeAt> {
    let mut linked: Vec<_> = state
        .pages
        .values()
        .filter(|other| other.id != id && other.meta.trashed.is_none())
        .filter(|other| state.behavior(&other.meta.kind) == Behavior::Bible)
        .filter_map(|other| Some((other, other.meta.story_date.as_ref()?)))
        .filter(|(other, _)| state.derived.sources(other.id, &names(other)).contains(&id))
        .collect();
    linked.sort_by_cached_key(|(other, _)| title_key(other));
    linked
        .into_iter()
        .map(|(other, life)| AgeAt {
            page: state.summary(other),
            age: age(life, day, calendar),
        })
        .collect()
}

/// Age on day `day` of something that lives over `life`, in plain words.
fn age(life: &StoryDate, day: i64, calendar: &StoryCalendar) -> String {
    let born = life.start.day;
    if day < born {
        return "not born yet".to_owned();
    }
    if life.end.as_ref().is_some_and(|end| day > end.day) {
        return "no longer alive".to_owned();
    }
    match calendar.years_between(born, day) {
        Some(1) => "1 year".to_owned(),
        Some(years) => format!("{years} years"),
        None => match day.saturating_sub(born) {
            1 => "1 day".to_owned(),
            days => format!("{days} days"),
        },
    }
}
