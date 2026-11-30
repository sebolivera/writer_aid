//! `cargo xtask budget`: suppression counts against `quality/budget.toml`.

use std::cmp::Ordering;
use std::collections::BTreeMap;

use crate::budget_rust;
use crate::budget_toml as tomls;
use crate::failure::Failure;
use crate::gate::{Verdict, single};
use crate::util::{has_ext, read, read_optional, say, tracked_files};

type Counts = BTreeMap<String, usize>;

fn add(counts: &mut Counts, key: &str, amount: usize) {
    let slot = counts.entry(key.to_owned()).or_insert(0);
    *slot = slot.saturating_add(amount);
}

fn scan_rust(counts: &mut Counts, text: &str) {
    let found = budget_rust::count(text);
    add(counts, "rust.expect", found.expect);
    add(counts, "rust.allow", found.allow);
    add(counts, "rust.unsafe", found.unsafe_code);
}

fn scan_editor(counts: &mut Counts, text: &str) {
    add(
        counts,
        "editor.biome_ignores",
        text.matches("biome-ignore").count(),
    );
    add(
        counts,
        "editor.ts_expect_error",
        text.matches("@ts-expect-error").count(),
    );
    add(
        counts,
        "editor.ts_ignore",
        text.matches("@ts-ignore").count(),
    );
}

fn scan_configs(counts: &mut Counts) {
    let deny = read_optional("deny.toml").unwrap_or_default();
    add(
        counts,
        "deny.advisory_ignores",
        tomls::advisory_ignores(&deny),
    );
    add(counts, "deny.bans_skips", tomls::bans_skips(&deny));
    let config = read_optional("supply-chain/config.toml").unwrap_or_default();
    add(
        counts,
        "vet.exemptions",
        tomls::vet_entries(&config, "exemptions"),
    );
    let audits = read_optional("supply-chain/audits.toml").unwrap_or_default();
    add(
        counts,
        "vet.trusted",
        tomls::vet_entries(&audits, "trusted"),
    );
    let typos = read_optional("typos.toml").unwrap_or_default();
    add(counts, "typos.ignores", tomls::typos_ignores(&typos));
    let allowlist = read_optional("supply-chain/dep-age-allowlist.toml").unwrap_or_default();
    add(
        counts,
        "dep_age.allowlist",
        tomls::dep_age_allowlist(&allowlist),
    );
}

/// Counts every budgeted suppression in the working tree.
fn collect(files: &[String]) -> Counts {
    let mut counts = Counts::new();
    for rel in files {
        let Some(text) = read_optional(rel) else {
            continue;
        };
        if has_ext(rel, "rs") {
            scan_rust(&mut counts, &text);
        } else if rel.ends_with("Cargo.toml") {
            add(
                &mut counts,
                "rust.manifest_allows",
                tomls::manifest_allows(&text),
            );
        } else if rel.starts_with("editor/") && (has_ext(rel, "ts") || has_ext(rel, "tsx")) {
            scan_editor(&mut counts, &text);
        }
    }
    scan_configs(&mut counts);
    counts
}

fn limits(text: &str) -> Result<BTreeMap<String, BTreeMap<String, usize>>, Failure> {
    toml::from_str(text).map_err(|error| Failure::new("budget", &format!("budget.toml: {error}")))
}

/// Runs the gate.
pub(crate) fn check() -> Result<Verdict, Failure> {
    let budget = limits(&read("budget", "quality/budget.toml")?)?;
    let counts = collect(&tracked_files("budget")?);
    say("category                         count  budget");
    let mut over = Vec::new();
    for (section, entries) in &budget {
        for (name, allowed) in entries {
            let key = format!("{section}.{name}");
            let found = counts.get(&key).copied().unwrap_or(0);
            let note = match found.cmp(allowed) {
                Ordering::Greater => {
                    over.push(key.clone());
                    "  OVER BUDGET".to_owned()
                },
                Ordering::Less => format!("  lower budget to {found}"),
                Ordering::Equal => String::new(),
            };
            say(&format!("{key:<32} {found:>5}  {allowed:>6}{note}"));
        }
    }
    if over.is_empty() {
        Ok(Verdict::Pass)
    } else {
        Err(Failure::new(
            "budget",
            &format!("over budget: {}", over.join(", ")),
        ))
    }
}

/// Runs the command.
pub(crate) fn run(_args: &[String]) -> Result<(), Failure> {
    single("budget", check)
}
