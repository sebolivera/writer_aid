//! `cargo xtask quick`: the fast pre-commit check.

use crate::failure::Failure;
use crate::gate::{Outcome, Verdict, summarize, timed};
use crate::{budget, gates, sizes};

type Gate = fn() -> Result<Verdict, Failure>;

/// Runs the command.
pub(crate) fn run(_args: &[String]) -> Result<(), Failure> {
    let list: [(&str, Gate); 5] = [
        ("fmt", gates::fmt),
        ("budget", budget::check),
        ("sizes", sizes::check),
        ("typos", gates::typos),
        ("clippy", gates::clippy),
    ];
    let outcomes: Vec<Outcome> = list
        .into_iter()
        .map(|(name, gate)| timed(name, gate))
        .collect();
    summarize(&outcomes)
}
