//! Calendar arithmetic without extra crates.

use std::time::{SystemTime, UNIX_EPOCH};

/// Days since 1970-01-01 for a civil date.
pub(crate) const fn days_from_civil(year: i64, month: i64, day: i64) -> i64 {
    let year = if month <= 2 { year - 1 } else { year };
    let era = year.div_euclid(400);
    let yoe = year - era * 400;
    let shifted = if month > 2 { month - 3 } else { month + 9 };
    let doy = (153 * shifted + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// Civil date `(year, month, day)` for days since 1970-01-01.
pub(crate) fn civil_from_days(days: i64) -> (i64, i64, i64) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    (year, month, day)
}

/// Parses `YYYY-MM-DD` into days since the epoch.
pub(crate) fn parse_date(text: &str) -> Option<i64> {
    let year = text.get(0..4)?.parse().ok()?;
    let month = text.get(5..7)?.parse().ok()?;
    let day = text.get(8..10)?.parse().ok()?;
    ((1..=12).contains(&month) && (1..=31).contains(&day))
        .then(|| days_from_civil(year, month, day))
}

/// Parses `YYYY-MM-DDTHH:MM:SS...` (taken as UTC) into epoch seconds.
pub(crate) fn parse_timestamp(text: &str) -> Option<i64> {
    let days = parse_date(text)?;
    let hours: i64 = text.get(11..13)?.parse().ok()?;
    let minutes: i64 = text.get(14..16)?.parse().ok()?;
    let seconds: i64 = text.get(17..19)?.parse().ok()?;
    Some(days * 86_400 + hours * 3600 + minutes * 60 + seconds)
}

/// The current time in epoch seconds.
pub(crate) fn now_secs() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .ok()
        .and_then(|elapsed| i64::try_from(elapsed.as_secs()).ok())
        .unwrap_or(0)
}

/// Today as `YYYY-MM-DD`.
pub(crate) fn today_string() -> String {
    let (year, month, day) = civil_from_days(now_secs().div_euclid(86_400));
    format!("{year:04}-{month:02}-{day:02}")
}

#[cfg(test)]
mod tests {
    use super::{civil_from_days, days_from_civil, parse_date, parse_timestamp};

    #[test]
    fn round_trips() {
        assert_eq!(days_from_civil(1970, 1, 1), 0, "epoch");
        assert_eq!(
            civil_from_days(days_from_civil(2026, 11, 28)),
            (2026, 11, 28),
            "round trip"
        );
        assert_eq!(
            civil_from_days(days_from_civil(2024, 2, 29)),
            (2024, 2, 29),
            "leap day"
        );
    }

    #[test]
    fn parses_text() {
        assert_eq!(parse_date("1970-01-02"), Some(1), "date");
        assert_eq!(
            parse_timestamp("1970-01-01T00:01:01Z"),
            Some(61),
            "timestamp"
        );
        assert_eq!(parse_date("nope"), None, "garbage");
    }
}
