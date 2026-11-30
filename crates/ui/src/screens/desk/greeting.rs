//! The desk's greeting: by the time of day, with today's date and the sync status.

use js_sys::Date;
use leptos::prelude::{ClassAttribute, ElementChild, IntoView, RwSignal, component, view};

use super::sync::SyncButton;

/// Day names in JavaScript's order (0 = Sunday).
const WEEKDAYS: [&str; 7] = [
    "Sunday",
    "Monday",
    "Tuesday",
    "Wednesday",
    "Thursday",
    "Friday",
    "Saturday",
];

/// Month names in JavaScript's order (0 = January).
const MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];

/// A greeting for a local hour (0 to 23).
pub const fn greeting(hour: u32) -> &'static str {
    match hour {
        5..=11 => "Good morning",
        12..=17 => "Good afternoon",
        _ => "Good evening",
    }
}

/// "Sunday 29 November", from JavaScript's day of the week (0 = Sunday), day of the month
/// and month (0 = January).
pub fn date_line(weekday: u32, day: u32, month: u32) -> String {
    let name = |names: &[&'static str], at: u32| {
        usize::try_from(at)
            .ok()
            .and_then(|at| names.get(at))
            .copied()
            .unwrap_or_default()
    };
    format!(
        "{} {day} {}",
        name(&WEEKDAYS, weekday),
        name(&MONTHS, month)
    )
    .trim()
    .to_owned()
}

/// The greeting, today's date and the sync status (which opens the sync panel).
#[component]
pub fn Greeting(
    /// Whether the sync panel is open.
    sync: RwSignal<bool>,
) -> impl IntoView {
    let now = Date::new_0();
    let hello = greeting(now.get_hours());
    let date = date_line(now.get_day(), now.get_date(), now.get_month());
    view! {
        <header class="wa-desk__hello">
            <div class="wa-desk__hello-text">
                <h2 class="wa-desk__greeting">{hello}</h2>
                <p class="wa-desk__date">{date}</p>
            </div>
            <SyncButton open=sync />
        </header>
    }
}

#[cfg(test)]
mod tests {
    use super::{date_line, greeting};

    #[test]
    fn greetings_follow_the_clock() {
        assert_eq!(greeting(5), "Good morning", "early");
        assert_eq!(greeting(12), "Good afternoon", "noon");
        assert_eq!(greeting(18), "Good evening", "evening");
        assert_eq!(greeting(2), "Good evening", "small hours");
    }

    #[test]
    fn dates_read_day_first() {
        assert_eq!(date_line(0, 29, 10), "Sunday 29 November", "sunday");
        assert_eq!(date_line(6, 1, 0), "Saturday 1 January", "saturday");
        assert_eq!(date_line(9, 3, 99), "3", "out of range names are dropped");
    }
}
