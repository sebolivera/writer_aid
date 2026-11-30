//! The time source: the system clock, which tests can move forward.

use std::sync::atomic::{AtomicI64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use wa_domain::Timestamp;

/// Wall-clock time, so timers keep counting while a phone sleeps.
///
/// Holds an offset that only tests change.
#[derive(Debug, Default)]
pub(crate) struct Clock {
    offset_ms: AtomicI64,
}

impl Clock {
    /// The current time.
    pub(crate) fn now(&self) -> Timestamp {
        let system = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |since| {
                i64::try_from(since.as_millis()).unwrap_or(i64::MAX)
            });
        Timestamp::from_millis(system.saturating_add(self.offset_ms.load(Ordering::Relaxed)))
    }

    /// Moves this clock forward by `millis`.
    #[cfg(test)]
    pub(crate) fn advance(&self, millis: i64) {
        self.offset_ms.fetch_add(millis, Ordering::Relaxed);
    }
}
