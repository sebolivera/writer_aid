//! Instants and calendar days, without any clock: callers pass "now" in.

mod iso;

use serde::{Deserialize, Serialize};

const MILLIS_PER_MINUTE: i64 = 60_000;
const MILLIS_PER_DAY: i64 = 86_400_000;

/// Milliseconds since the Unix epoch, in UTC.
#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
#[serde(transparent)]
pub struct Timestamp(i64);

impl Timestamp {
    /// Wraps a millisecond count.
    pub const fn from_millis(millis: i64) -> Self {
        Self(millis)
    }

    /// The millisecond count.
    pub const fn millis(self) -> i64 {
        self.0
    }

    /// The local calendar day of this instant, given the local UTC offset in minutes.
    pub fn day(self, utc_offset_minutes: i32) -> DayKey {
        let local = self
            .0
            .saturating_add(i64::from(utc_offset_minutes) * MILLIS_PER_MINUTE);
        let days = local.div_euclid(MILLIS_PER_DAY);
        DayKey(i32::try_from(days).unwrap_or(if days < 0 { i32::MIN } else { i32::MAX }))
    }

    /// ISO 8601 text in UTC, such as `2026-12-06T10:00:00.000Z`; `None` outside years 0–9999.
    pub fn to_iso(self) -> Option<String> {
        iso::format(self.0)
    }

    /// Reads ISO 8601 UTC text as [`Timestamp::to_iso`] writes it (seconds optional).
    pub fn parse_iso(text: &str) -> Option<Self> {
        iso::parse(text).map(Self)
    }
}

/// A local calendar day, counted from 1970-01-01 (day 0, a Thursday).
#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
#[serde(transparent)]
pub struct DayKey(i32);

impl DayKey {
    /// Wraps a day number.
    pub const fn new(days_since_epoch: i32) -> Self {
        Self(days_since_epoch)
    }

    /// The day number.
    pub const fn get(self) -> i32 {
        self.0
    }

    /// Day of the week, 0 = Monday … 6 = Sunday.
    pub const fn weekday(self) -> u8 {
        let monday_based = (self.0 + 3).rem_euclid(7);
        monday_based.to_le_bytes()[0]
    }

    /// The Monday that starts this day's week.
    #[must_use]
    pub const fn week_start(self) -> Self {
        Self(self.0 - (self.0 + 3).rem_euclid(7))
    }

    /// The day `count` days later.
    #[must_use]
    pub const fn plus(self, count: i32) -> Self {
        Self(self.0.saturating_add(count))
    }
}

#[cfg(test)]
mod tests {
    use super::{DayKey, Timestamp};

    #[test]
    fn epoch_is_a_thursday() {
        assert_eq!(DayKey::new(0).weekday(), 3, "1970-01-01 was a Thursday");
        assert_eq!(
            DayKey::new(0).week_start(),
            DayKey::new(-3),
            "week starts on Monday"
        );
    }

    #[test]
    fn offset_moves_the_day() {
        let late_evening_utc = Timestamp::from_millis(86_400_000 - 1);
        assert_eq!(
            late_evening_utc.day(0),
            DayKey::new(0),
            "still day 0 in UTC"
        );
        assert_eq!(
            late_evening_utc.day(60),
            DayKey::new(1),
            "already day 1 in UTC+1"
        );
    }
}
