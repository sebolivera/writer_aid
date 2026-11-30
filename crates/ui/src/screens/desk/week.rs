//! The week card: today's words in a ring, then Monday to Sunday as bars with today marked.
//! Calm on purpose: no streaks and no missed goals; the days ahead simply wait.

use leptos::prelude::{
    AriaAttributes, ClassAttribute, CollectView, ElementChild, Get, GlobalAttributes, IntoView,
    RwSignal, StyleAttribute, component, view,
};
use wa_domain::WeekSummary;

use crate::clock;
use crate::components::Icon;

/// Day initials, Monday first.
const INITIALS: [&str; 7] = ["M", "T", "W", "T", "F", "S", "S"];

/// Day names, Monday first.
const NAMES: [&str; 7] = [
    "Monday",
    "Tuesday",
    "Wednesday",
    "Thursday",
    "Friday",
    "Saturday",
    "Sunday",
];

/// A count with thousands separators: "1,204".
pub fn grouped(number: u32) -> String {
    let digits = number.to_string();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3);
    for (at, digit) in digits.chars().enumerate() {
        if at > 0 && (digits.len() - at).is_multiple_of(3) {
            out.push(',');
        }
        out.push(digit);
    }
    out
}

/// What the ring shows: the count, shortened from ten thousand ("12k").
pub fn ring_label(words: u32) -> String {
    if words < 10_000 {
        grouped(words)
    } else {
        format!("{}k", words / 1000)
    }
}

/// The two lines beside the ring: today's words, then the days written this week.
pub fn lines(week: &WeekSummary) -> (String, String) {
    let words = match week.words_today {
        0 => "No words yet today".to_owned(),
        1 => "1 word today".to_owned(),
        many => format!("{} words today", grouped(many)),
    };
    let days = match week.days_written {
        0 => "A fresh week".to_owned(),
        days => format!("{days} of 7 days this week"),
    };
    (words, days)
}

/// How full the ring is: today against the average of the other days written this week
/// (full as soon as anything is written on the first day).
pub fn ring(week: &WeekSummary, today: usize) -> f64 {
    let others: Vec<u32> = week
        .week
        .iter()
        .enumerate()
        .filter(|(at, words)| *at != today && **words > 0)
        .map(|(_at, words)| *words)
        .collect();
    let total = others
        .iter()
        .fold(0_u32, |sum, words| sum.saturating_add(*words));
    let days = u32::try_from(others.len()).unwrap_or(u32::MAX);
    let today_words = f64::from(week.words_today);
    if days == 0 {
        return if week.words_today > 0 { 1.0 } else { 0.0 };
    }
    (today_words / (f64::from(total) / f64::from(days))).clamp(0.0, 1.0)
}

/// Bar heights from 0 to 1, against the week's best day.
pub fn heights(week: &WeekSummary) -> [f64; 7] {
    let best = week.week.iter().copied().max().unwrap_or(0).max(1);
    week.week.map(|words| f64::from(words) / f64::from(best))
}

/// The week card; nothing until the numbers arrive.
#[component]
pub fn WeekCard(
    /// This week's numbers.
    week: RwSignal<Option<WeekSummary>>,
) -> impl IntoView {
    let today = usize::from(clock::now().day(clock::utc_offset_minutes()).weekday());
    move || week.get().map(|summary| card(&summary, today))
}

fn card(summary: &WeekSummary, today: usize) -> impl IntoView + use<> {
    let (words, days) = lines(summary);
    let fill = format!("--wa-progress: {:.3}", ring(summary, today));
    let bars = heights(summary)
        .into_iter()
        .zip(summary.week)
        .enumerate()
        .map(|(at, (height, count))| bar(at, height, count, today))
        .collect_view();
    view! {
        <section class="wa-card wa-desk__card wa-desk__week" aria-label="This week">
            <h3 class="wa-desk__card-title"><Icon name="calendar_view_week" />"This week"</h3>
            <div class="wa-desk__today">
                <span class="wa-progress wa-desk__ring" style=fill aria-hidden="true">
                    {ring_label(summary.words_today)}
                </span>
                <div class="wa-desk__today-text">
                    <p class="wa-desk__today-words">{words}</p>
                    <p class="wa-desk__today-days">{days}</p>
                </div>
            </div>
            <ol class="wa-desk__bars">{bars}</ol>
        </section>
    }
}

/// One day: a bar and its initial; days ahead stay empty.
fn bar(at: usize, height: f64, words: u32, today: usize) -> impl IntoView {
    let state = match at.cmp(&today) {
        core::cmp::Ordering::Less => "past",
        core::cmp::Ordering::Equal => "today",
        core::cmp::Ordering::Greater => "ahead",
    };
    let name = NAMES.get(at).copied().unwrap_or_default();
    let label = if at > today {
        format!("{name}: still ahead")
    } else {
        format!("{name}: {} words", grouped(words))
    };
    view! {
        <li class=format!("wa-desk__day wa-desk__day--{state}") title=label.clone() aria-label=label>
            <span class="wa-desk__bar" style=format!("--wa-bar: {height:.3}")></span>
            <span class="wa-desk__initial" aria-hidden="true">{INITIALS.get(at).copied()}</span>
        </li>
    }
}

#[cfg(test)]
mod tests {
    use wa_domain::WeekSummary;

    use super::{grouped, heights, lines, ring, ring_label};

    fn week(days: [u32; 7], today: usize) -> WeekSummary {
        WeekSummary {
            words_today: days.get(today).copied().unwrap_or(0),
            days_written: u8::try_from(days.iter().filter(|words| **words > 0).count()).unwrap(),
            week: days,
        }
    }

    #[test]
    fn numbers_read_naturally() {
        assert_eq!(grouped(0), "0", "zero");
        assert_eq!(grouped(1204), "1,204", "thousands");
        assert_eq!(grouped(1_234_567), "1,234,567", "millions");
        assert_eq!(ring_label(12_345), "12k", "short in the ring");
        let busy = lines(&week([520, 140, 0, 890, 210, 610, 380], 6));
        assert_eq!(
            busy,
            (
                "380 words today".to_owned(),
                "6 of 7 days this week".to_owned()
            ),
            "week"
        );
        let fresh = lines(&WeekSummary::default());
        assert_eq!(
            fresh,
            ("No words yet today".to_owned(), "A fresh week".to_owned()),
            "empty"
        );
    }

    #[test]
    fn the_ring_compares_today_with_a_usual_day() {
        let usual = week([400, 0, 200, 300, 0, 0, 0], 3);
        assert!((ring(&usual, 3) - 1.0).abs() < 1e-9, "300 against 300");
        let half = week([400, 0, 200, 150, 0, 0, 0], 3);
        assert!((ring(&half, 3) - 0.5).abs() < 1e-9, "150 against 300");
        assert!(
            (ring(&week([0, 0, 90, 0, 0, 0, 0], 2), 2) - 1.0).abs() < 1e-9,
            "first day"
        );
        assert!(ring(&WeekSummary::default(), 0).abs() < 1e-9, "nothing yet");
    }

    #[test]
    fn bars_scale_to_the_best_day() {
        let scaled = heights(&week([500, 250, 0, 0, 0, 0, 0], 1));
        assert!(
            (scaled[0] - 1.0).abs() < 1e-9 && (scaled[1] - 0.5).abs() < 1e-9,
            "scaled"
        );
        assert!(
            heights(&WeekSummary::default())
                .iter()
                .all(|h| h.abs() < 1e-9),
            "empty week"
        );
    }
}
