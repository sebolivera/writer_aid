//! One moment of a story date: year, month and day through the calendar (or a plain day
//! number without months), and a time of day.

use leptos::either::Either;
use leptos::prelude::{
    AriaAttributes, ClassAttribute, CollectView, ElementChild, Get, GetUntracked, GlobalAttributes,
    IntoView, Memo, OnAttribute, PropAttribute, RwSignal, With, WithUntracked, component,
    event_target_value, view,
};
use wa_domain::{CalendarDate, StoryCalendar, StoryDate, StoryMoment, from_plain_day, plain_day};

use super::super::super::session::PageState;
use super::change;
use crate::state::{AppState, use_app};

/// Id of the list of day parts the time fields suggest.
pub const DAY_PARTS_LIST: &str = "wa-day-parts";

/// Which moment of a date a picker edits.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum End {
    /// When it starts.
    Start,
    /// When it ends.
    End,
}

/// The moment `end` of `date`.
pub const fn pick(date: &StoryDate, end: End) -> Option<&StoryMoment> {
    match end {
        End::Start => Some(&date.start),
        End::End => date.end.as_ref(),
    }
}

/// Changes the moment `end` of the date on screen and saves it.
fn set(app: AppState, state: PageState, end: End, delayed: bool, f: impl FnOnce(&mut StoryMoment)) {
    change(app, state, delayed, |date| {
        let moment = date.as_mut().and_then(|date| match end {
            End::Start => Some(&mut date.start),
            End::End => date.end.as_mut(),
        });
        if let Some(moment) = moment {
            f(moment);
        }
    });
}

/// The day number of `date` with one part changed; the day is kept within its month.
pub fn moved(calendar: &StoryCalendar, date: CalendarDate) -> Option<i64> {
    let days = calendar.months.get(date.month)?.days;
    calendar.day(CalendarDate {
        day: date.day.clamp(1, days),
        ..date
    })
}

/// The picker of one moment.
#[component]
pub fn MomentPicker(
    /// The page on screen.
    state: PageState,
    /// The story calendar.
    calendar: RwSignal<StoryCalendar>,
    /// Which moment.
    end: End,
    /// What it is called: "On", "Born"…
    label: Memo<&'static str>,
) -> impl IntoView {
    let app = use_app();
    let moment = Memo::new(move |_| {
        state.meta.with(|meta| {
            meta.story_date
                .as_ref()
                .and_then(|date| pick(date, end))
                .cloned()
        })
    });
    let months = Memo::new(move |_| calendar.with(|calendar| calendar.year_days().is_some()));
    let time = move || moment.with(|shown| shown.as_ref().map_or_default(|m| m.time.clone()));
    let on_time = move |event| {
        let typed = event_target_value(&event);
        set(app, state, end, true, |at| at.time = typed);
    };
    let parts = move || {
        if months.get() {
            Either::Left(
                view! { <DateParts state=state calendar=calendar end=end moment=moment /> },
            )
        } else {
            Either::Right(view! { <PlainDay state=state end=end moment=moment /> })
        }
    };
    view! {
        <div class="wa-when__moment" role="group" aria-label=move || label.get()>
            <span class="wa-sheet-field__label">{move || label.get()}</span>
            <div class="wa-when__parts">
                {parts}
                <input
                    class="wa-sheet-field__input wa-when__time"
                    list=DAY_PARTS_LIST
                    autocomplete="off"
                    aria-label="Time of day"
                    placeholder="Time of day"
                    prop:value=time
                    on:input=on_time
                />
            </div>
        </div>
    }
}

/// One change to a calendar date.
type Change = Box<dyn FnOnce(&mut CalendarDate)>;

/// Year, month and day selectors.
#[component]
fn DateParts(
    state: PageState,
    calendar: RwSignal<StoryCalendar>,
    end: End,
    moment: Memo<Option<StoryMoment>>,
) -> impl IntoView {
    let app = use_app();
    let parts = Memo::new(move |_| {
        let day = moment.with(|shown| shown.as_ref().map(|m| m.day))?;
        calendar.with(|calendar| calendar.date(day))
    });
    let month_days = Memo::new(move |_| {
        let at = parts.get().map_or(0, |date| date.month);
        calendar.with(|calendar| calendar.months.get(at).map_or(1, |month| month.days))
    });
    let to = move |change: Change| {
        let Some(mut date) = parts.get_untracked() else {
            return;
        };
        change(&mut date);
        if let Some(day) = calendar.with_untracked(|calendar| moved(calendar, date)) {
            set(app, state, end, false, |at| at.day = day);
        }
    };
    let on_year = move |event| {
        if let Ok(year) = event_target_value(&event).trim().parse::<i64>() {
            to(Box::new(move |date| date.year = year));
        }
    };
    let on_month = move |event| {
        if let Ok(month) = event_target_value(&event).parse::<usize>() {
            to(Box::new(move |date| date.month = month));
        }
    };
    let on_day = move |event| {
        if let Ok(day) = event_target_value(&event).parse::<u32>() {
            to(Box::new(move |date| date.day = day));
        }
    };
    let year = move || parts.get().map_or_default(|date| date.year.to_string());
    let month_options = move || {
        let names: Vec<String> =
            calendar.with(|c| (0..c.months.len()).map(|at| c.month_name(at)).collect());
        names.into_iter().enumerate().map(|(at, name)| view! {
            <option value=at.to_string() prop:selected=move || parts.get().is_some_and(|date| date.month == at)>{name}</option>
        }).collect_view()
    };
    let day_options = move || {
        (1..=month_days.get()).map(|day| view! {
            <option value=day.to_string() prop:selected=move || parts.get().is_some_and(|date| date.day == day)>{day.to_string()}</option>
        }).collect_view()
    };
    view! {
        <select class="wa-sheet-field__input wa-when__day" aria-label="Day" on:change=on_day>{day_options}</select>
        <select class="wa-sheet-field__input wa-when__month" aria-label="Month" on:change=on_month>{month_options}</select>
        <input class="wa-sheet-field__input wa-when__year" aria-label="Year" inputmode="numeric" autocomplete="off" prop:value=year on:input=on_year />
    }
}

/// A plain day number, for calendars without months.
#[component]
fn PlainDay(state: PageState, end: End, moment: Memo<Option<StoryMoment>>) -> impl IntoView {
    let app = use_app();
    let shown = move || {
        moment.with(|shown| {
            shown
                .as_ref()
                .map_or_default(|m| plain_day(m.day).to_string())
        })
    };
    let on_day = move |event| {
        let typed = event_target_value(&event).trim().parse::<i64>().ok();
        if let Some(number) = typed.and_then(from_plain_day) {
            set(app, state, end, false, |at| {
                at.day = number;
            });
        }
    };
    view! {
        <span class="wa-when__unit">"Day"</span>
        <input class="wa-sheet-field__input wa-when__year" aria-label="Day number" inputmode="numeric" autocomplete="off" prop:value=shown on:input=on_day />
    }
}

#[cfg(test)]
mod tests {
    use wa_domain::{CalendarDate, Extra, Month, StoryCalendar};

    use super::moved;

    #[test]
    fn a_day_past_the_end_of_a_shorter_month_moves_to_its_last_day() {
        let month = |days| Month {
            name: String::new(),
            days,
            extra: Extra::new(),
        };
        let calendar = StoryCalendar {
            months: vec![month(30), month(5)],
            ..StoryCalendar::default()
        };
        let date = CalendarDate {
            year: 1,
            month: 1,
            day: 30,
        };
        assert_eq!(moved(&calendar, date), Some(34));
        assert_eq!(moved(&calendar, CalendarDate { month: 7, ..date }), None);
    }
}
