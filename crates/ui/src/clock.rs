//! Wall-clock time from the browser, and short human phrases for it.

use js_sys::{BigInt, Date};
use wa_domain::Timestamp;
use wasm_bindgen::JsValue;

/// Milliseconds in a minute.
const MINUTE_MS: i64 = 60_000;

/// Now, as the backend wants it (the epoch if the clock cannot be read).
pub fn now() -> Timestamp {
    Timestamp::from_millis(whole(Date::now()))
}

/// The writer's offset from UTC in minutes, east positive, as `stats.week` wants it.
pub fn utc_offset_minutes() -> i32 {
    let west = whole(Date::new_0().get_timezone_offset());
    i32::try_from(west).map_or(0, i32::saturating_neg)
}

/// A whole JS number as an integer, without a lossy cast; 0 if it is not finite.
fn whole(number: f64) -> i64 {
    BigInt::new(&JsValue::from_f64(number.trunc()))
        .ok()
        .and_then(|big| i64::try_from(big).ok())
        .unwrap_or(0)
}

/// "just now", "2 minutes ago", "3 hours ago", "yesterday", "5 days ago".
pub fn ago(now: Timestamp, then: Timestamp) -> String {
    let minutes = now.millis().saturating_sub(then.millis()) / MINUTE_MS;
    let hours = minutes / 60;
    let days = hours / 24;
    match (minutes, hours, days) {
        (..1, _, _) => "just now".to_owned(),
        (1, _, _) => "a minute ago".to_owned(),
        (2..60, _, _) => format!("{minutes} minutes ago"),
        (_, 1, _) => "an hour ago".to_owned(),
        (_, 2..24, _) => format!("{hours} hours ago"),
        (_, _, 1) => "yesterday".to_owned(),
        (_, _, _) => format!("{days} days ago"),
    }
}

#[cfg(test)]
mod tests {
    use wa_domain::Timestamp;

    use super::ago;

    fn minutes_before(minutes: i64) -> (Timestamp, Timestamp) {
        let now = 1_800_000_000_000;
        (
            Timestamp::from_millis(now),
            Timestamp::from_millis(now - minutes * 60_000),
        )
    }

    #[test]
    fn phrases_follow_the_gap() {
        let cases = [
            (0, "just now"),
            (1, "a minute ago"),
            (2, "2 minutes ago"),
            (59, "59 minutes ago"),
            (60, "an hour ago"),
            (125, "2 hours ago"),
            (24 * 60, "yesterday"),
            (3 * 24 * 60, "3 days ago"),
            (-5, "just now"),
        ];
        for (minutes, phrase) in cases {
            let (now, then) = minutes_before(minutes);
            assert_eq!(ago(now, then), phrase, "{minutes} minutes");
        }
    }
}
