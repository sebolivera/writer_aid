//! Story calendars: invented months and weekdays. A story date is stored as a day number
//! (day 0 is the first day of `first_year`) and only shown through the calendar, so
//! changing the calendar later moves how dates read, never which day they are.

use serde::{Deserialize, Serialize};

use crate::page::Extra;

/// Most months a calendar may have.
pub const MAX_MONTHS: usize = 100;
/// Most days one month may have.
pub const MAX_MONTH_DAYS: u32 = 10_000;
/// Most weekday names a calendar may have.
pub const MAX_WEEKDAYS: usize = 100;
/// Day numbers (and first years) further than this from 0 are refused.
pub const MAX_DAY: i64 = 1_000_000_000;

/// The calendar of an invented world. Without months, days read "Day 12".
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StoryCalendar {
    /// Months in the order of a year.
    #[serde(default)]
    pub months: Vec<Month>,
    /// Names of the days of the week; day 0 is the first. May be empty.
    #[serde(default)]
    pub weekdays: Vec<String>,
    /// The year day 0 belongs to.
    #[serde(default = "first_year")]
    pub first_year: i64,
    /// How a year reads: `#` stands for its number, such as `Year # of the Tide`.
    /// Without `#` the number comes first (`312 AT`); empty reads `Year 312`.
    #[serde(default)]
    pub year_format: String,
    /// Keys this version does not know; written back untouched.
    #[serde(flatten)]
    pub extra: Extra,
}

/// One month of a story calendar.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Month {
    /// Its name; empty reads "Month 3".
    pub name: String,
    /// How many days it has, at least 1.
    pub days: u32,
    /// Keys this version does not know; written back untouched.
    #[serde(flatten)]
    pub extra: Extra,
}

/// A day as the calendar names it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct CalendarDate {
    /// The year.
    pub year: i64,
    /// The month, counted from 0.
    pub month: usize,
    /// The day of the month, counted from 1.
    pub day: u32,
}

/// The number a day reads as without months: day 0 is "Day 1", day -1 "Day -1"; there is
/// no "Day 0", as there is no year 0.
pub const fn plain_day(day: i64) -> i64 {
    if day >= 0 { day.saturating_add(1) } else { day }
}

/// The day number "Day `shown`" stands for; `None` for 0, which no day reads as.
pub const fn from_plain_day(shown: i64) -> Option<i64> {
    match shown {
        0 => None,
        1.. => Some(shown - 1),
        _ => Some(shown),
    }
}

const fn first_year() -> i64 {
    1
}

impl Default for StoryCalendar {
    fn default() -> Self {
        Self {
            months: Vec::new(),
            weekdays: Vec::new(),
            first_year: first_year(),
            year_format: String::new(),
            extra: Extra::new(),
        }
    }
}

impl StoryCalendar {
    /// Why this calendar cannot be used, in plain words; `None` if it can.
    pub fn problem(&self) -> Option<&'static str> {
        if self.months.len() > MAX_MONTHS {
            return Some("A calendar has at most 100 months.");
        }
        if self
            .months
            .iter()
            .any(|month| month.days == 0 || month.days > MAX_MONTH_DAYS)
        {
            return Some("A month has between 1 and 10000 days.");
        }
        if self.weekdays.len() > MAX_WEEKDAYS {
            return Some("A week has at most 100 days.");
        }
        if self.first_year.abs() > MAX_DAY {
            return Some("The first year is too far away.");
        }
        None
    }

    /// Days in a year; `None` without months, or for a calendar that cannot be used.
    pub fn year_days(&self) -> Option<i64> {
        if self.months.is_empty() || self.problem().is_some() {
            return None;
        }
        Some(self.months.iter().map(|month| i64::from(month.days)).sum())
    }

    /// The date of day number `day`; `None` without months or beyond [`MAX_DAY`].
    pub fn date(&self, day: i64) -> Option<CalendarDate> {
        let length = self.year_days()?;
        if day.abs() > MAX_DAY {
            return None;
        }
        let year = self.first_year.checked_add(day.div_euclid(length))?;
        let mut left = day.rem_euclid(length);
        for (month, entry) in self.months.iter().enumerate() {
            let days = i64::from(entry.days);
            if left < days {
                let of_month = u32::try_from(left).ok()?.checked_add(1)?;
                return Some(CalendarDate {
                    year,
                    month,
                    day: of_month,
                });
            }
            left -= days;
        }
        None
    }

    /// The day number of `date`; `None` if the calendar has no such day or it is too far.
    pub fn day(&self, date: CalendarDate) -> Option<i64> {
        let length = self.year_days()?;
        let month = self.months.get(date.month)?;
        if date.day == 0 || date.day > month.days {
            return None;
        }
        let before: i64 = self
            .months
            .iter()
            .take(date.month)
            .map(|earlier| i64::from(earlier.days))
            .sum();
        let years = date.year.checked_sub(self.first_year)?;
        let day = years
            .checked_mul(length)?
            .checked_add(before)?
            .checked_add(i64::from(date.day) - 1)?;
        (day.abs() <= MAX_DAY).then_some(day)
    }

    /// The weekday of day number `day`, if the calendar names weekdays.
    pub fn weekday(&self, day: i64) -> Option<&str> {
        let count = i64::try_from(self.weekdays.len()).ok().filter(|n| *n > 0)?;
        let at = usize::try_from(day.rem_euclid(count)).ok()?;
        self.weekdays.get(at).map(String::as_str)
    }

    /// The name of month `month` (from 0).
    pub fn month_name(&self, month: usize) -> String {
        match self.months.get(month) {
            Some(entry) if !entry.name.trim().is_empty() => entry.name.trim().to_owned(),
            _ => format!("Month {}", month.saturating_add(1)),
        }
    }

    /// How year `year` reads.
    pub fn year_name(&self, year: i64) -> String {
        let format = self.year_format.trim();
        if format.is_empty() {
            format!("Year {year}")
        } else if format.contains('#') {
            format.replace('#', &year.to_string())
        } else {
            format!("{year} {format}")
        }
    }

    /// How day number `day` reads: "Moonday 14 Thaw, Year 312" or, without months, "Day 15".
    pub fn day_name(&self, day: i64) -> String {
        let Some(date) = self.date(day) else {
            return format!("Day {}", plain_day(day));
        };
        let named = format!(
            "{} {}, {}",
            date.day,
            self.month_name(date.month),
            self.year_name(date.year)
        );
        match self
            .weekday(day)
            .map(str::trim)
            .filter(|name| !name.is_empty())
        {
            Some(weekday) => format!("{weekday} {named}"),
            None => named,
        }
    }

    /// Whole years from day `born` to day `at`, if the calendar has months and `at` is not
    /// before `born`.
    pub fn years_between(&self, born: i64, at: i64) -> Option<i64> {
        let (from, to) = (self.date(born)?, self.date(at)?);
        if at < born {
            return None;
        }
        let years = to.year.checked_sub(from.year)?;
        Some(if (to.month, to.day) < (from.month, from.day) {
            years - 1
        } else {
            years
        })
    }
}

#[cfg(test)]
mod tests;
