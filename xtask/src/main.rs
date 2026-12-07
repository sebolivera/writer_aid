//! Developer automation for Writer Aid: `cargo xtask <command>`.
//!
//! Each command lives in its own module exposing `run(args)`.
//! Run `cargo xtask help` for the list.

mod android;
mod budget;
mod budget_rust;
mod budget_toml;
mod bump;
#[cfg(test)]
mod bump_tests;
mod ci;
mod commit_msg;
mod dates;
mod demo;
mod depage;
mod depage_index;
mod editor;
mod failure;
mod fixtures;
mod gate;
mod gates;
mod help;
mod licenses;
mod licenses_cargo;
mod licenses_files;
mod licenses_npm;
#[cfg(test)]
mod licenses_tests;
mod licenses_text;
mod quick;
mod setup;
mod shots;
mod shots_server;
mod sizes;
mod tokens;
mod util;

use std::process::ExitCode;

use failure::Failure;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (command, rest) = args
        .split_first()
        .map_or(("help", &[][..]), |(first, rest)| (first.as_str(), rest));
    let outcome: Result<(), Failure> = match command {
        "android" => android::run(rest),
        "budget" => budget::run(rest),
        "bump" => bump::run(rest),
        "ci" => ci::run(rest),
        "commit-msg" => commit_msg::run(rest),
        "demo" => demo::run(rest),
        "dep-age" => depage::run(rest),
        "editor" => editor::run(rest),
        "fixtures" => fixtures::run(rest),
        "licenses" => licenses::run(rest),
        "quick" => quick::run(rest),
        "setup" => setup::run(rest),
        "shots" => shots::run(rest),
        "sizes" => sizes::run(rest),
        "tokens" => tokens::run(rest),
        _ => {
            help::run(rest);
            Ok(())
        },
    };
    match outcome {
        Ok(()) => ExitCode::SUCCESS,
        Err(failure) => {
            failure.report();
            ExitCode::FAILURE
        },
    }
}
