//! `cargo xtask ci [--fast]`: every gate CI runs, then a summary.

use crate::failure::Failure;
use crate::gate::{Outcome, Verdict, summarize, timed};
use crate::{budget, depage, fixtures, gates, sizes};

type Gate = fn() -> Result<Verdict, Failure>;

const ALWAYS: [(&str, Gate); 14] = [
    ("fmt", gates::fmt),
    ("clippy", gates::clippy),
    ("clippy-wasm", gates::clippy_wasm),
    ("budget", budget::check),
    ("sizes", sizes::check),
    ("fixtures", fixtures::check),
    ("typos", gates::typos),
    ("docs", gates::docs),
    ("nextest", gates::nextest),
    ("doctests", gates::doctests),
    ("deny", gates::deny),
    ("vet", gates::vet),
    ("shear", gates::shear),
    ("editor", gates::editor),
];

const SLOW: [(&str, Gate); 2] = [("coverage", gates::coverage), ("dep-age", depage::check)];

/// Runs the command.
pub(crate) fn run(args: &[String]) -> Result<(), Failure> {
    let fast = args.iter().any(|arg| arg == "--fast");
    let slow: &[(&str, Gate)] = if fast { &[] } else { &SLOW };
    let mut outcomes: Vec<Outcome> = ALWAYS
        .iter()
        .chain(slow)
        .map(|(name, gate)| timed(name, *gate))
        .collect();
    outcomes.push(timed("zizmor", gates::zizmor));
    summarize(&outcomes)
}
