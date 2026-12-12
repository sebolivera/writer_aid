//! When something happens in the story: a day number with an optional time of day, or a
//! range of them (a scene over several days, a character's life).

use serde::{Deserialize, Serialize};

use crate::calendar::StoryCalendar;
use crate::page::Extra;

/// Parts of the day a writer can type instead of a clock time, with the minute they sort at.
pub const DAY_PARTS: [(&str, u32); 8] = [
    ("midnight", 0),
    ("dawn", 360),
    ("morning", 540),
    ("noon", 720),
    ("afternoon", 900),
    ("dusk", 1110),
    ("evening", 1140),
    ("night", 1320),
];

/// One moment in story time.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StoryMoment {
    /// Day number: day 0 is the first day of the calendar's first year.
    pub day: i64,
    /// Time of day as the writer typed it: a part of the day, `HH:MM`, or any words.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub time: String,
    /// Keys this version does not know; written back untouched.
    #[serde(flatten)]
    pub extra: Extra,
}

/// When a page happens in the story: a moment, or from `start` to `end`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StoryDate {
    /// When it starts (or is born).
    pub start: StoryMoment,
    /// When it ends (or dies), if that is known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub end: Option<StoryMoment>,
    /// Keys this version does not know; written back untouched.
    #[serde(flatten)]
    pub extra: Extra,
}

impl StoryMoment {
    /// The moment `day`, without a time.
    pub const fn on(day: i64) -> Self {
        Self {
            day,
            time: String::new(),
            extra: Extra::new(),
        }
    }

    /// Sorts moments: by day, then untimed first, then by time of day.
    pub fn order(&self) -> (i64, Option<u32>) {
        (self.day, minutes(&self.time))
    }

    /// How the moment reads in `calendar`: its day, then its time.
    pub fn name(&self, calendar: &StoryCalendar) -> String {
        let day = calendar.day_name(self.day);
        match self.time.trim() {
            "" => day,
            time => format!("{day} · {time}"),
        }
    }
}

impl StoryDate {
    /// A date on day `day` only.
    pub const fn on(day: i64) -> Self {
        Self {
            start: StoryMoment::on(day),
            end: None,
            extra: Extra::new(),
        }
    }

    /// How the date reads in `calendar`; a range ending the same day names it once.
    pub fn name(&self, calendar: &StoryCalendar) -> String {
        let start = self.start.name(calendar);
        match &self.end {
            None => start,
            Some(end) if end.day == self.start.day && !end.time.trim().is_empty() => {
                format!("{start} – {}", end.time.trim())
            },
            Some(end) if end.day == self.start.day => start,
            Some(end) => format!("{start} – {}", end.name(calendar)),
        }
    }

    /// The last day the date covers.
    pub fn last_day(&self) -> i64 {
        self.end
            .as_ref()
            .map_or(self.start.day, |end| end.day.max(self.start.day))
    }
}

/// The minute of the day `time` stands for: a part of the day or `H:MM`; `None` otherwise.
pub fn minutes(time: &str) -> Option<u32> {
    let time = time.trim().to_lowercase();
    if let Some((_, at)) = DAY_PARTS.iter().find(|(part, _)| *part == time) {
        return Some(*at);
    }
    let (hours, mins) = time.split_once(':')?;
    let digits = |text: &str| !text.is_empty() && text.bytes().all(|byte| byte.is_ascii_digit());
    if !digits(hours) || !digits(mins) || hours.len() > 2 || mins.len() != 2 {
        return None;
    }
    let (hours, mins): (u32, u32) = (hours.parse().ok()?, mins.parse().ok()?);
    (hours < 24 && mins < 60).then_some(hours * 60 + mins)
}

#[cfg(test)]
mod tests {
    use super::{StoryDate, StoryMoment, minutes};
    use crate::calendar::StoryCalendar;

    #[test]
    fn times_sort_by_the_clock() {
        assert_eq!(minutes(" Dawn "), Some(360));
        assert_eq!(minutes("7:05"), Some(425));
        assert_eq!(minutes("23:59"), Some(1439));
        for odd in ["24:00", "7:5", "after supper", "-1:00", ""] {
            assert_eq!(minutes(odd), None, "{odd}");
        }
        let mut late = StoryMoment::on(3);
        late.time = "night".to_owned();
        assert!(StoryMoment::on(3).order() < late.order(), "untimed first");
        assert!(late.order() < StoryMoment::on(4).order());
    }

    #[test]
    fn ranges_read_once_per_day() {
        let plain = StoryCalendar::default();
        let mut date = StoryDate::on(0);
        date.start.time = "dawn".to_owned();
        assert_eq!(date.name(&plain), "Day 1 · dawn");
        let mut end = StoryMoment::on(0);
        end.time = "noon".to_owned();
        date.end = Some(end);
        assert_eq!(date.name(&plain), "Day 1 · dawn – noon");
        date.end = Some(StoryMoment::on(2));
        assert_eq!(date.name(&plain), "Day 1 · dawn – Day 3");
        assert_eq!(date.last_day(), 2);
    }

    #[test]
    fn a_stored_date_keeps_unknown_keys_and_writes_no_empty_ones() {
        let stored = r#"{"start":{"day":-4,"later":1},"later":[2]}"#;
        let date: StoryDate = serde_json::from_str(stored).unwrap();
        assert_eq!(serde_json::to_string(&date).unwrap(), stored);
    }
}
