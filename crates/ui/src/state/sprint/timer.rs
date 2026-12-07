//! A writing sprint as plain values: its clock, its word delta and the words that end it.

/// The lengths offered, in minutes, with their labels.
pub const LENGTHS: [(u32, &str); 4] = [
    (10, "10 min"),
    (15, "15 min"),
    (25, "25 min"),
    (45, "45 min"),
];

/// The length offered until the writer picks another one.
pub const FIRST_LENGTH: u32 = 25;

/// Milliseconds in a minute.
const MINUTE_MS: i64 = 60_000;

/// Where a sprint's clock stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Clock {
    /// Counting down to this time (milliseconds since the epoch).
    Running(i64),
    /// Held with these milliseconds to go.
    Paused(i64),
}

/// One sprint: its length, its clock and the words the vault held when it started.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Sprint {
    /// The chosen length in minutes.
    pub minutes: u32,
    /// Running or paused.
    pub clock: Clock,
    /// Words in the vault at the start.
    pub start_words: u32,
}

impl Sprint {
    /// A sprint of `minutes` starting at `now` with `words` in the vault.
    pub fn start(minutes: u32, now: i64, words: u32) -> Self {
        Self {
            minutes,
            clock: Clock::Running(now.saturating_add(i64::from(minutes).saturating_mul(MINUTE_MS))),
            start_words: words,
        }
    }

    /// Milliseconds left at `now`, never below zero.
    pub fn left(&self, now: i64) -> i64 {
        match self.clock {
            Clock::Running(ends) => ends.saturating_sub(now).max(0),
            Clock::Paused(left) => left.max(0),
        }
    }

    /// Whether time is up at `now` (a paused sprint never ends by itself).
    pub fn is_over(&self, now: i64) -> bool {
        matches!(self.clock, Clock::Running(_)) && self.left(now) == 0
    }

    /// Whether the clock is held.
    pub const fn is_paused(&self) -> bool {
        matches!(self.clock, Clock::Paused(_))
    }

    /// The same sprint held at `now`; a paused one is unchanged.
    #[must_use]
    pub fn pause(self, now: i64) -> Self {
        let left = self.left(now);
        match self.clock {
            Clock::Running(_) => Self {
                clock: Clock::Paused(left),
                ..self
            },
            Clock::Paused(_) => self,
        }
    }

    /// The same sprint running again from `now`; a running one is unchanged.
    #[must_use]
    pub const fn resume(self, now: i64) -> Self {
        match self.clock {
            Clock::Paused(left) => Self {
                clock: Clock::Running(now.saturating_add(left)),
                ..self
            },
            Clock::Running(_) => self,
        }
    }

    /// Whole minutes written by `now` (pauses left out).
    pub fn minutes_spent(&self, now: i64) -> u32 {
        let total = i64::from(self.minutes).saturating_mul(MINUTE_MS);
        let spent = total.saturating_sub(self.left(now)) / MINUTE_MS;
        u32::try_from(spent.max(0)).unwrap_or(self.minutes)
    }

    /// Net words since the start, given the vault's words now; deletions count, never below zero.
    pub const fn net(&self, words: u32) -> u32 {
        words.saturating_sub(self.start_words)
    }
}

/// Time left as "m:ss", rounded up to the second.
pub fn clock_text(left: i64) -> String {
    let seconds = left.max(0).saturating_add(999) / 1000;
    format!("{}:{:02}", seconds / 60, seconds % 60)
}

/// The closing words: "Sprint over: 312 words in 25 minutes", or "Sprint stopped: …".
pub fn summary(over: bool, words: u32, minutes: u32) -> String {
    let head = if over {
        "Sprint over"
    } else {
        "Sprint stopped"
    };
    let words = match words {
        1 => "1 word".to_owned(),
        n => format!("{n} words"),
    };
    let time = match minutes {
        0 => "under a minute".to_owned(),
        1 => "1 minute".to_owned(),
        n => format!("{n} minutes"),
    };
    format!("{head}: {words} in {time}")
}

#[cfg(test)]
mod tests {
    use super::{Sprint, clock_text, summary};

    const START: i64 = 1_800_000_000_000;
    const MINUTE: i64 = 60_000;

    #[test]
    fn counts_down_and_ends() {
        let sprint = Sprint::start(10, START, 500);
        assert_eq!(sprint.left(START), 10 * MINUTE, "full length");
        assert!(!sprint.is_over(START + 10 * MINUTE - 1), "one ms to go");
        assert!(sprint.is_over(START + 10 * MINUTE), "time is up");
        assert_eq!(sprint.left(START + 11 * MINUTE), 0, "never negative");
        assert_eq!(sprint.minutes_spent(START + 11 * MINUTE), 10, "capped");
    }

    #[test]
    fn a_pause_holds_the_clock() {
        let sprint = Sprint::start(10, START, 0).pause(START + 3 * MINUTE);
        assert!(sprint.is_paused(), "paused");
        assert_eq!(
            sprint.pause(START + 5 * MINUTE),
            sprint,
            "pausing twice changes nothing"
        );
        let later = START + 60 * MINUTE;
        assert!(
            !sprint.is_over(later),
            "a paused sprint never ends by itself"
        );
        assert_eq!(sprint.left(later), 7 * MINUTE, "the clock held");
        assert_eq!(sprint.minutes_spent(later), 3, "pauses do not count");
        let running = sprint.resume(later);
        assert_eq!(
            running.resume(later + 1),
            running,
            "resuming twice changes nothing"
        );
        assert!(
            running.is_over(later + 7 * MINUTE),
            "ends seven minutes after resuming"
        );
    }

    #[test]
    fn the_delta_is_net_and_never_negative() {
        let sprint = Sprint::start(25, START, 1_000);
        assert_eq!(sprint.net(1_312), 312, "words added");
        assert_eq!(sprint.net(1_000), 0, "nothing yet");
        assert_eq!(sprint.net(900), 0, "more deleted than written shows zero");
    }

    #[test]
    fn texts_read_well() {
        assert_eq!(clock_text(25 * MINUTE), "25:00", "full");
        assert_eq!(clock_text(61_001), "1:02", "rounded up");
        assert_eq!(clock_text(-5), "0:00", "never negative");
        assert_eq!(
            summary(true, 312, 25),
            "Sprint over: 312 words in 25 minutes",
            "over"
        );
        assert_eq!(
            summary(false, 1, 1),
            "Sprint stopped: 1 word in 1 minute",
            "singular"
        );
        assert_eq!(
            summary(false, 0, 0),
            "Sprint stopped: 0 words in under a minute",
            "early"
        );
    }
}
