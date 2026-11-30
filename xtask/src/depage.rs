//! `cargo xtask dep-age`: every locked registry crate must be at least 14 days old.

use std::collections::BTreeSet;
use std::path::PathBuf;

use serde::Deserialize;

use crate::dates::{now_secs, parse_date, today_string};
use crate::depage_index::{agent, fetch, pubtime};
use crate::failure::Failure;
use crate::gate::{Verdict, single};
use crate::util::{read, read_optional, root, say};

const MIN_AGE_SECS: i64 = 14 * 86_400;
const THREADS: usize = 16;

#[derive(Deserialize)]
struct Entry {
    name: String,
    version: String,
    reason: String,
    expires: String,
}

#[derive(Deserialize, Default)]
struct Allowlist {
    #[serde(default)]
    allow: Vec<Entry>,
}

fn locked_packages() -> Result<BTreeSet<(String, String)>, Failure> {
    let lock: toml::Table = toml::from_str(&read("dep-age", "Cargo.lock")?)
        .map_err(|error| Failure::new("dep-age", &format!("Cargo.lock: {error}")))?;
    let packages = lock
        .get("package")
        .and_then(toml::Value::as_array)
        .cloned()
        .unwrap_or_default();
    Ok(packages
        .iter()
        .filter_map(toml::Value::as_table)
        .filter(|pkg| {
            pkg.get("source")
                .and_then(toml::Value::as_str)
                .is_some_and(|s| s.starts_with("registry+"))
        })
        .filter_map(|pkg| {
            let name = pkg.get("name")?.as_str()?;
            let version = pkg.get("version")?.as_str()?;
            Some((name.to_owned(), version.to_owned()))
        })
        .collect())
}

fn check_chunk(chunk: &[(String, String)], cache: &std::path::Path, now: i64) -> Vec<String> {
    let agent = agent();
    chunk
        .iter()
        .filter_map(|(name, version)| match fetch(&agent, cache, name) {
            Err(error) => Some(error),
            Ok(body) => match pubtime(&body, version) {
                Some(time) if now - time < MIN_AGE_SECS => {
                    Some(format!("young:{name}:{version}:{}", (now - time) / 86_400))
                },
                Some(_) | None => None,
            },
        })
        .collect()
}

fn scan(packages: &[(String, String)], cache: &std::path::Path) -> Vec<String> {
    let now = now_secs();
    let size = packages.len().div_ceil(THREADS).max(1);
    std::thread::scope(|scope| {
        packages
            .chunks(size)
            .map(|chunk| scope.spawn(move || check_chunk(chunk, cache, now)))
            .collect::<Vec<_>>()
            .into_iter()
            .flat_map(|handle| match handle.join() {
                Ok(found) => found,
                Err(_payload) => vec!["worker thread panicked".to_owned()],
            })
            .collect()
    })
}

fn judge(findings: &[String], allowlist: &Allowlist) -> Vec<String> {
    let today = parse_date(&today_string()).unwrap_or(0);
    let mut problems: Vec<String> = allowlist
        .allow
        .iter()
        .filter(|entry| parse_date(&entry.expires).is_none_or(|day| day < today))
        .map(|entry| {
            format!(
                "allowlist entry {} {} expired or invalid ({})",
                entry.name, entry.version, entry.expires
            )
        })
        .collect();
    for finding in findings {
        let parts: Vec<&str> = finding.splitn(4, ':').collect();
        let [tag, name, version, age] = parts.as_slice() else {
            problems.push(finding.clone());
            continue;
        };
        let allowed = allowlist
            .allow
            .iter()
            .find(|e| e.name == *name && e.version == *version);
        if let (Some(entry), true) = (allowed, *tag == "young") {
            say(&format!(
                "  allowed young crate {name} {version}: {}",
                entry.reason
            ));
        } else if *tag == "young" {
            problems.push(format!("{name} {version} is only {age} days old"));
        } else {
            problems.push(finding.clone());
        }
    }
    problems
}

/// Runs the gate.
pub(crate) fn check() -> Result<Verdict, Failure> {
    let allowlist: Allowlist = match read_optional("supply-chain/dep-age-allowlist.toml") {
        Some(text) => toml::from_str(&text)
            .map_err(|error| Failure::new("dep-age", &format!("allowlist: {error}")))?,
        None => Allowlist::default(),
    };
    let packages: Vec<(String, String)> = locked_packages()?.into_iter().collect();
    let cache: PathBuf = root().join("target/dep-age-cache").join(today_string());
    std::fs::create_dir_all(&cache)
        .map_err(|error| Failure::new("dep-age", &format!("cache dir: {error}")))?;
    say(&format!("checking {} registry packages", packages.len()));
    let problems = judge(&scan(&packages, &cache), &allowlist);
    for problem in &problems {
        say(&format!("  {problem}"));
    }
    if problems.is_empty() {
        Ok(Verdict::Pass)
    } else {
        Err(Failure::new(
            "dep-age",
            &format!("{} problem(s)", problems.len()),
        ))
    }
}

/// Runs the command.
pub(crate) fn run(_args: &[String]) -> Result<(), Failure> {
    single("dep-age", check)
}
