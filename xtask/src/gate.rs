//! Gate results: timing, the ✓/✗ line and the summary table.

use std::time::Instant;

use crate::failure::Failure;
use crate::util::say;

/// How a gate that did not fail ended.
#[derive(Debug)]
pub(crate) enum Verdict {
    /// The gate ran and passed.
    Pass,
    /// The gate was skipped, with the reason.
    Skip(String),
}

/// Final state of one gate.
#[derive(Debug)]
pub(crate) enum State {
    /// Passed.
    Pass,
    /// Skipped, with the reason.
    Skip(String),
    /// Failed, with the explanation.
    Fail(String),
}

/// A finished gate.
#[derive(Debug)]
pub(crate) struct Outcome {
    /// Gate name.
    pub(crate) name: String,
    /// How it ended.
    pub(crate) state: State,
    /// Wall-clock seconds.
    pub(crate) secs: f64,
}

/// Runs a gate, prints its ✓/✗ line with timing and returns the outcome.
pub(crate) fn timed(name: &str, gate: impl FnOnce() -> Result<Verdict, Failure>) -> Outcome {
    let start = Instant::now();
    let result = gate();
    let secs = start.elapsed().as_secs_f64();
    let state = match result {
        Ok(Verdict::Pass) => State::Pass,
        Ok(Verdict::Skip(reason)) => State::Skip(reason),
        Err(failure) => State::Fail(failure.message().to_owned()),
    };
    match &state {
        State::Pass => say(&format!("✓ {name} ({secs:.1}s)")),
        State::Skip(reason) => say(&format!("- {name} skipped: {reason}")),
        State::Fail(message) => say(&format!("✗ {name} ({secs:.1}s): {message}")),
    }
    Outcome {
        name: name.to_owned(),
        state,
        secs,
    }
}

/// Runs one gate as a whole command.
pub(crate) fn single(
    name: &str,
    gate: impl FnOnce() -> Result<Verdict, Failure>,
) -> Result<(), Failure> {
    match timed(name, gate).state {
        State::Fail(_) => Err(Failure::new(name, "gate failed, details above")),
        State::Pass | State::Skip(_) => Ok(()),
    }
}

/// Prints the summary table and fails if any gate failed.
pub(crate) fn summarize(outcomes: &[Outcome]) -> Result<(), Failure> {
    say("");
    say("gate                     result   time");
    let mut failed = 0_usize;
    for outcome in outcomes {
        let mark = match outcome.state {
            State::Pass => "✓ pass",
            State::Skip(_) => "- skip",
            State::Fail(_) => {
                failed = failed.saturating_add(1);
                "✗ FAIL"
            },
        };
        say(&format!(
            "{:<24} {mark}  {:>6.1}s",
            outcome.name, outcome.secs
        ));
    }
    if failed == 0 {
        say("all gates passed");
        Ok(())
    } else {
        Err(Failure::new("ci", &format!("{failed} gate(s) failed")))
    }
}
