//! `cargo xtask sizes`: file length limits from `quality/limits.toml`.

use serde::Deserialize;

use crate::failure::Failure;
use crate::gate::{Verdict, single};
use crate::util::{has_ext, read, read_optional, say, tracked_files};

#[derive(Deserialize)]
struct Lines {
    code: usize,
    docs: usize,
}

#[derive(Deserialize)]
struct Exclude {
    paths: Vec<String>,
}

#[derive(Deserialize)]
struct Limits {
    lines: Lines,
    exclude: Exclude,
}

const CODE_EXTENSIONS: [&str; 5] = [".rs", ".ts", ".css", ".html", ".js"];
const GENERATED_DIRS: [&str; 4] = ["dist", "node_modules", "target", "vendor"];

fn excluded(rel: &str, limits: &Limits) -> bool {
    let listed = limits.exclude.paths.iter().any(|entry| {
        if entry.ends_with('/') {
            rel.starts_with(entry.as_str())
        } else {
            rel == entry
        }
    });
    let generated = rel.split('/').any(|part| GENERATED_DIRS.contains(&part))
        || rel.starts_with("crates/app/gen/")
        || rel.ends_with(".min.js");
    listed || generated
}

fn limit_for(rel: &str, limits: &Limits) -> Option<usize> {
    if has_ext(rel, "md") {
        Some(limits.lines.docs)
    } else {
        CODE_EXTENSIONS
            .iter()
            .any(|ext| rel.ends_with(ext))
            .then_some(limits.lines.code)
    }
}

/// Lists `(path, lines, limit)` for every file over its limit.
fn offenders(files: &[String], limits: &Limits) -> Vec<(String, usize, usize)> {
    files
        .iter()
        .filter(|rel| !excluded(rel, limits))
        .filter_map(|rel| {
            let limit = limit_for(rel, limits)?;
            let lines = read_optional(rel)?.lines().count();
            (lines > limit).then(|| (rel.clone(), lines, limit))
        })
        .collect()
}

/// Runs the gate.
pub(crate) fn check() -> Result<Verdict, Failure> {
    let limits: Limits = toml::from_str(&read("sizes", "quality/limits.toml")?)
        .map_err(|error| Failure::new("sizes", &format!("limits.toml: {error}")))?;
    let found = offenders(&tracked_files("sizes")?, &limits);
    for (rel, lines, limit) in &found {
        say(&format!("  {rel}: {lines} lines (limit {limit})"));
    }
    if found.is_empty() {
        Ok(Verdict::Pass)
    } else {
        Err(Failure::new(
            "sizes",
            &format!("{} file(s) over the limit", found.len()),
        ))
    }
}

/// Runs the command.
pub(crate) fn run(_args: &[String]) -> Result<(), Failure> {
    single("sizes", check)
}
