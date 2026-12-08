//! Words for story time: gaps between scenes, and dates next to the scene before.

use wa_domain::StoryDate;

/// How far apart two scenes are: "The next day", "3 days later".
pub fn gap_words(days: i64) -> String {
    match days {
        0 => "Same day".to_owned(),
        1 => "The next day".to_owned(),
        days => format!("{days} days later"),
    }
}

/// How far `days` lies from the page in the lens: "2 days before", "the same day".
pub fn distance(days: i64, before: bool) -> String {
    match (days, before) {
        (0, _) => "The same day".to_owned(),
        (1, true) => "The day before".to_owned(),
        (1, false) => "The day after".to_owned(),
        (days, true) => format!("{days} days before"),
        (days, false) => format!("{days} days after"),
    }
}

/// The date line of a timeline entry: only the time on the same day as the one before.
pub fn shown_when(date: &StoryDate, when: &str, same_day: bool) -> String {
    let time = date.start.time.trim();
    match (same_day, time) {
        (true, "") => "Same day".to_owned(),
        (true, time) => format!("Same day · {time}"),
        (false, _) => when.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use wa_domain::StoryDate;

    use super::{distance, gap_words, shown_when};

    #[test]
    fn gaps_and_distances_read_naturally() {
        assert_eq!(gap_words(1), "The next day");
        assert_eq!(gap_words(12), "12 days later");
        assert_eq!(distance(0, true), "The same day");
        assert_eq!(distance(1, false), "The day after");
        assert_eq!(distance(4, true), "4 days before");
    }

    #[test]
    fn a_same_day_entry_names_only_its_time() {
        let mut date = StoryDate::on(3);
        assert_eq!(shown_when(&date, "Day 4", false), "Day 4");
        assert_eq!(shown_when(&date, "Day 4", true), "Same day");
        date.start.time = "dusk".to_owned();
        assert_eq!(shown_when(&date, "Day 4 · dusk", true), "Same day · dusk");
    }
}
