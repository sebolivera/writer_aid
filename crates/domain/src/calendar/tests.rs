use proptest::prelude::{Just, Strategy, any, prop, prop_assert, prop_assert_eq, proptest};

use super::{CalendarDate, MAX_DAY, Month, StoryCalendar, from_plain_day, plain_day};
use crate::page::Extra;

fn month(name: &str, days: u32) -> Month {
    Month {
        name: name.to_owned(),
        days,
        extra: Extra::new(),
    }
}

fn tide() -> StoryCalendar {
    StoryCalendar {
        months: vec![month("Thaw", 30), month("Bloom", 31), month("Ember", 5)],
        weekdays: vec!["Moonday".to_owned(), "Tideday".to_owned()],
        first_year: 300,
        year_format: "Year # of the Tide".to_owned(),
        ..StoryCalendar::default()
    }
}

fn calendars() -> impl Strategy<Value = StoryCalendar> {
    let months = prop::collection::vec(1_u32..400, 1..20);
    (months, -5000_i64..5000, 0_usize..9).prop_map(|(days, first_year, week)| StoryCalendar {
        months: days.into_iter().map(|days| month("", days)).collect(),
        weekdays: (0..week).map(|n| format!("W{n}")).collect(),
        first_year,
        ..StoryCalendar::default()
    })
}

fn dated() -> impl Strategy<Value = (StoryCalendar, CalendarDate)> {
    calendars().prop_flat_map(|calendar| {
        let months = calendar.months.len();
        (Just(calendar), 0..months, -3000_i64..3000).prop_flat_map(|(calendar, at, year)| {
            let days = calendar.months[at].days;
            (Just(calendar), 1..=days).prop_map(move |(calendar, day)| {
                let year = calendar.first_year + year;
                let date = CalendarDate {
                    year,
                    month: at,
                    day,
                };
                (calendar, date)
            })
        })
    })
}

proptest! {
    #[test]
    fn a_day_number_comes_back_from_its_date(calendar in calendars(), day in -MAX_DAY..=MAX_DAY) {
        let date = calendar.date(day).unwrap();
        prop_assert_eq!(calendar.day(date), Some(day));
        prop_assert!(date.day >= 1 && date.day <= calendar.months[date.month].days);
    }

    #[test]
    fn a_date_comes_back_from_its_day_number((calendar, date) in dated()) {
        let day = calendar.day(date).unwrap();
        prop_assert_eq!(calendar.date(day), Some(date));
    }

    #[test]
    fn the_next_day_is_the_next_date(calendar in calendars(), day in -100_000_i64..100_000) {
        let (today, next) = (calendar.date(day).unwrap(), calendar.date(day + 1).unwrap());
        prop_assert!(today < next);
    }

    #[test]
    fn a_plain_day_number_comes_back_from_how_it_reads(day in -MAX_DAY..=MAX_DAY) {
        prop_assert_eq!(from_plain_day(plain_day(day)), Some(day));
    }

    #[test]
    fn plain_days_never_fail(day in any::<i64>()) {
        let name = StoryCalendar::default().day_name(day);
        prop_assert!(name.starts_with("Day "));
    }
}

#[test]
fn plain_days_skip_day_zero() {
    let plain = StoryCalendar::default();
    let names: Vec<String> = [-2, -1, 0, 1].map(|day| plain.day_name(day)).into();
    assert_eq!(names, ["Day -2", "Day -1", "Day 1", "Day 2"]);
    assert_eq!(from_plain_day(0), None, "no day reads Day 0");
}

#[test]
fn days_read_through_the_calendar() {
    let tide = tide();
    assert_eq!(tide.day_name(0), "Moonday 1 Thaw, Year 300 of the Tide");
    assert_eq!(tide.day_name(31), "Tideday 2 Bloom, Year 300 of the Tide");
    assert_eq!(tide.day_name(66), "Moonday 1 Thaw, Year 301 of the Tide");
    assert_eq!(tide.day_name(-1), "Tideday 5 Ember, Year 299 of the Tide");
    assert_eq!(StoryCalendar::default().day_name(0), "Day 1");
}

#[test]
fn years_read_as_written() {
    let mut calendar = tide();
    calendar.year_format = "AT".to_owned();
    assert_eq!(calendar.year_name(312), "312 AT");
    calendar.year_format = String::new();
    assert_eq!(calendar.year_name(-4), "Year -4");
    calendar.months[1].name = " ".to_owned();
    assert_eq!(calendar.month_name(1), "Month 2");
}

#[test]
fn ages_count_whole_years() {
    let tide = tide();
    assert_eq!(tide.years_between(10, 10), Some(0));
    assert_eq!(tide.years_between(10, 75), Some(0), "a day short of a year");
    assert_eq!(tide.years_between(10, 76), Some(1));
    assert_eq!(tide.years_between(76, 10), None, "not born yet");
    assert_eq!(StoryCalendar::default().years_between(0, 900), None);
}

#[test]
fn broken_calendars_read_as_plain_days() {
    let mut calendar = tide();
    calendar.months[0].days = 0;
    assert!(calendar.problem().is_some());
    assert_eq!(calendar.day_name(3), "Day 4");
    assert_eq!(tide().date(MAX_DAY + 1), None);
    let far = CalendarDate {
        year: i64::MAX,
        month: 0,
        day: 1,
    };
    assert_eq!(tide().day(far), None);
}

#[test]
fn a_stored_calendar_keeps_unknown_keys_and_defaults() {
    let stored = r#"{"months":[{"name":"Thaw","days":30,"later":1}],"later":{"deep":[1]}}"#;
    let calendar: StoryCalendar = serde_json::from_str(stored).unwrap();
    assert_eq!(calendar.first_year, 1, "year 1 unless said otherwise");
    let written = serde_json::to_value(&calendar).unwrap();
    assert_eq!(written["months"][0]["later"], 1);
    assert_eq!(written["later"]["deep"][0], 1);
}
