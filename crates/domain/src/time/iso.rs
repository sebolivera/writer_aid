//! Timestamps as ISO 8601 text in UTC, such as `2026-12-06T10:00:00.000Z`.

const MILLIS_PER_DAY: i64 = 86_400_000;
const DAYS_PER_ERA: i64 = 146_097;
const EPOCH_SHIFT: i64 = 719_468;

/// `millis` as `YYYY-MM-DDTHH:MM:SS.mmmZ`; `None` outside the years 0000 to 9999.
pub(super) fn format(millis: i64) -> Option<String> {
    let days = millis.div_euclid(MILLIS_PER_DAY);
    let rest = millis.rem_euclid(MILLIS_PER_DAY);
    let (year, month, day) = civil(days);
    if !(0..=9999).contains(&year) {
        return None;
    }
    let (hour, minute) = (rest / 3_600_000, rest / 60_000 % 60);
    let (second, milli) = (rest / 1000 % 60, rest % 1000);
    Some(format!(
        "{year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}.{milli:03}Z"
    ))
}

/// Reads what [`format()`] writes; seconds and milliseconds may be left out.
pub(super) fn parse(text: &str) -> Option<i64> {
    let (date, time) = text.strip_suffix('Z')?.split_once('T')?;
    let mut date = date.split('-').map(number);
    let (year, month, day) = (date.next()??, date.next()??, date.next()??);
    let (clock, milli) = time.split_once('.').unwrap_or((time, "0"));
    let mut clock = clock.split(':').map(number);
    let (hour, minute) = (clock.next()??, clock.next()??);
    let second = clock.next().unwrap_or(Some(0))?;
    let scale = match milli.len() {
        1 => 100,
        2 => 10,
        3 => 1,
        _ => return None,
    };
    let milli = number(milli)? * scale;
    let fits = (1..=12).contains(&month)
        && (1..=31).contains(&day)
        && hour < 24
        && minute < 60
        && second < 60;
    if !fits || date.next().is_some() || clock.next().is_some() {
        return None;
    }
    let days = days_from_civil(year, month, day);
    Some(days * MILLIS_PER_DAY + ((hour * 60 + minute) * 60 + second) * 1000 + milli)
}

/// One to four ASCII digits.
fn number(text: &str) -> Option<i64> {
    let digits = !text.is_empty() && text.len() <= 4 && text.bytes().all(|b| b.is_ascii_digit());
    if digits { text.parse().ok() } else { None }
}

/// Year, month and day of a day counted from 1970-01-01 (proleptic Gregorian).
const fn civil(days: i64) -> (i64, i64, i64) {
    let shifted = days + EPOCH_SHIFT;
    let era = shifted.div_euclid(DAYS_PER_ERA);
    let of_era = shifted - era * DAYS_PER_ERA;
    let year_of_era = (of_era - of_era / 1460 + of_era / 36_524 - of_era / 146_096) / 365;
    let of_year = of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let shifted_month = (5 * of_year + 2) / 153;
    let day = of_year - (153 * shifted_month + 2) / 5 + 1;
    let month = if shifted_month < 10 {
        shifted_month + 3
    } else {
        shifted_month - 9
    };
    let year = year_of_era + era * 400 + if month <= 2 { 1 } else { 0 };
    (year, month, day)
}

/// The day counted from 1970-01-01 of a proleptic Gregorian date.
const fn days_from_civil(year: i64, month: i64, day: i64) -> i64 {
    let year = if month <= 2 { year - 1 } else { year };
    let era = year.div_euclid(400);
    let year_of_era = year - era * 400;
    let shifted_month = if month > 2 { month - 3 } else { month + 9 };
    let of_year = (153 * shifted_month + 2) / 5 + day - 1;
    let of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + of_year;
    era * DAYS_PER_ERA + of_era - EPOCH_SHIFT
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::{format, parse};

    #[test]
    fn known_instants() {
        let epoch = format(0);
        assert_eq!(epoch.as_deref(), Some("1970-01-01T00:00:00.000Z"), "epoch");
        let leap = 1_709_210_096_789;
        let text = format(leap);
        assert_eq!(
            text.as_deref(),
            Some("2024-02-29T12:34:56.789Z"),
            "leap day"
        );
        assert_eq!(parse("2024-02-29T12:34:56.789Z"), Some(leap), "read back");
        assert_eq!(parse("2024-02-29T12:34Z"), Some(1_709_210_040_000), "short");
        let before = format(-1);
        assert_eq!(
            before.as_deref(),
            Some("1969-12-31T23:59:59.999Z"),
            "before"
        );
        for bad in [
            "",
            "2024-02-29",
            "2024-13-01T00:00Z",
            "2024-02-29T25:00Z",
            "x-1-1T1:1Z",
            "2024-02-29T12:34:56.7890Z",
        ] {
            assert_eq!(parse(bad), None, "{bad:?} is refused");
        }
    }

    proptest! {
        #[test]
        fn every_written_instant_reads_back(millis in -62_167_219_200_000_i64..253_402_300_799_999) {
            let text = format(millis).unwrap();
            prop_assert_eq!(parse(&text), Some(millis), "{}", text);
        }
    }
}
