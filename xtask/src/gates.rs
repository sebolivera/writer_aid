//! The external-tool gates shared by `quick` and `ci`.

use crate::failure::Failure;
use crate::gate::Verdict;
use crate::util::{cargo, cmd, read, root, run, warn};

fn pass(result: Result<(), Failure>) -> Result<Verdict, Failure> {
    result.map(|()| Verdict::Pass)
}

/// `cargo fmt --check`.
pub(crate) fn fmt() -> Result<Verdict, Failure> {
    pass(run("fmt", &mut cargo(&["fmt", "--all", "--", "--check"])))
}

/// Clippy over the workspace on the native target.
pub(crate) fn clippy() -> Result<Verdict, Failure> {
    let args = [
        "clippy",
        "--workspace",
        "--all-targets",
        "--locked",
        "--",
        "-D",
        "warnings",
    ];
    pass(run("clippy", &mut cargo(&args)))
}

/// Clippy for the UI on the wasm target.
pub(crate) fn clippy_wasm() -> Result<Verdict, Failure> {
    let args = [
        "clippy",
        "-p",
        "wa-ui",
        "--target",
        "wasm32-unknown-unknown",
        "--locked",
        "--",
        "-D",
        "warnings",
    ];
    pass(run("clippy-wasm", &mut cargo(&args)))
}

/// Typos in sources and docs.
pub(crate) fn typos() -> Result<Verdict, Failure> {
    pass(run("typos", &mut cmd("typos", &[])))
}

/// Rustdoc with warnings denied.
pub(crate) fn docs() -> Result<Verdict, Failure> {
    let mut command = cargo(&[
        "doc",
        "--workspace",
        "--no-deps",
        "--document-private-items",
        "--locked",
    ]);
    command.env("RUSTDOCFLAGS", "-D warnings");
    pass(run("docs", &mut command))
}

/// Unit and integration tests through nextest.
pub(crate) fn nextest() -> Result<Verdict, Failure> {
    let args = [
        "nextest",
        "run",
        "--workspace",
        "--locked",
        "--profile",
        "ci",
    ];
    pass(run("nextest", &mut cargo(&args)))
}

/// Documentation tests.
pub(crate) fn doctests() -> Result<Verdict, Failure> {
    pass(run(
        "doctests",
        &mut cargo(&["test", "--doc", "--workspace", "--locked"]),
    ))
}

#[derive(serde::Deserialize)]
struct Limits {
    coverage: Coverage,
}

#[derive(serde::Deserialize)]
struct Coverage {
    lines: u32,
    crates: Vec<String>,
}

/// Line coverage of the crates listed in `quality/limits.toml`.
pub(crate) fn coverage() -> Result<Verdict, Failure> {
    let limits: Limits = toml::from_str(&read("coverage", "quality/limits.toml")?)
        .map_err(|error| Failure::new("coverage", &format!("limits.toml: {error}")))?;
    let floor = limits.coverage.lines.to_string();
    let mut args = vec!["llvm-cov", "nextest", "--locked", "--profile", "ci"];
    for krate in &limits.coverage.crates {
        args.extend(["-p", krate.as_str()]);
    }
    args.extend(["--fail-under-lines", floor.as_str()]);
    pass(run("coverage", &mut cargo(&args)))
}

/// Licences, bans, advisories and sources.
pub(crate) fn deny() -> Result<Verdict, Failure> {
    pass(run("deny", &mut cargo(&["deny", "--locked", "check"])))
}

/// Supply-chain audits; skipped until `supply-chain/` exists.
pub(crate) fn vet() -> Result<Verdict, Failure> {
    if !root().join("supply-chain").is_dir() {
        warn("warning: supply-chain/ missing, skipping cargo vet");
        return Ok(Verdict::Skip("supply-chain/ missing".to_owned()));
    }
    pass(run("vet", &mut cargo(&["vet", "--locked"])))
}

/// Unused dependencies.
pub(crate) fn shear() -> Result<Verdict, Failure> {
    pass(run("shear", &mut cargo(&["shear"])))
}

/// Editor type-check, lint and unit tests.
pub(crate) fn editor() -> Result<Verdict, Failure> {
    if !root().join("editor/node_modules").is_dir() {
        run(
            "editor",
            &mut cmd("pnpm", &["--dir", "editor", "install", "--frozen-lockfile"]),
        )?;
    }
    run(
        "editor",
        &mut cmd("pnpm", &["--dir", "editor", "run", "check"]),
    )?;
    pass(run(
        "editor",
        &mut cmd("pnpm", &["--dir", "editor", "run", "test"]),
    ))
}

/// Workflow security lint; skipped without `.github`.
pub(crate) fn zizmor() -> Result<Verdict, Failure> {
    if !root().join(".github").is_dir() {
        return Ok(Verdict::Skip(".github missing".to_owned()));
    }
    pass(run("zizmor", &mut cmd("zizmor", &[".github"])))
}
