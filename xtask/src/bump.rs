//! `cargo xtask bump X.Y.Z`: on a new branch `release/vX.Y.Z`, sets the version everywhere,
//! closes the changelog section and commits `chore(release): vX.Y.Z`. Merging that PR tags
//! and releases (`.github/workflows/tag-release.yml`).

use crate::dates::today_string;
use crate::failure::Failure;
use crate::util::{capture, cargo, cmd, read, root, run as run_cmd, say, write_atomic};

const GATE: &str = "bump";
const CARGO: &str = "Cargo.toml";
const TAURI: &str = "crates/app/tauri.conf.json";
const CHANGELOG: &str = "CHANGELOG.md";
const UNRELEASED: &str = "## Unreleased";

fn fail(message: &str) -> Failure {
    Failure::new(GATE, message)
}

/// `X.Y.Z` as numbers; anything else, such as a `v` prefix or a suffix, is refused.
pub(crate) fn parse_version(text: &str) -> Option<[u64; 3]> {
    let mut parts = text.split('.');
    let mut out = [0_u64; 3];
    for slot in &mut out {
        let part = parts.next()?;
        let canonical = !part.is_empty() && (part == "0" || !part.starts_with('0'));
        if !canonical || !part.bytes().all(|byte| byte.is_ascii_digit()) {
            return None;
        }
        *slot = part.parse().ok()?;
    }
    parts.next().is_none().then_some(out)
}

/// The workspace version in `Cargo.toml`, and the file with it replaced by `next`.
pub(crate) fn set_cargo(text: &str, next: &str) -> Option<(String, String)> {
    let start = text.find("[workspace.package]")?;
    let line_at = start + text.get(start..)?.find("\nversion = \"")? + 1;
    let value_at = line_at + "version = \"".len();
    let value_end = value_at + text.get(value_at..)?.find('"')?;
    let current = text.get(value_at..value_end)?.to_owned();
    let mut out = text.get(..value_at)?.to_owned();
    out.push_str(next);
    out.push_str(text.get(value_end..)?);
    Some((current, out))
}

/// `tauri.conf.json` with its top-level `"version"` replaced by `next`.
pub(crate) fn set_tauri(text: &str, current: &str, next: &str) -> Option<String> {
    let old = format!("\"version\": \"{current}\"");
    (text.matches(&old).count() == 1)
        .then(|| text.replacen(&old, &format!("\"version\": \"{next}\""), 1))
}

/// The changelog with the `Unreleased` entries moved under `next`, dated `date`. Refused
/// when there is nothing to release.
pub(crate) fn cut_changelog(text: &str, next: &str, date: &str) -> Option<String> {
    let at = text.find(&format!("{UNRELEASED}\n"))?;
    let body_at = at + UNRELEASED.len() + 1;
    let body_end = text
        .get(body_at..)?
        .find("\n## ")
        .map_or(text.len(), |end| body_at + end + 1);
    let has_entries = text
        .get(body_at..body_end)?
        .lines()
        .any(|line| line.starts_with("- "));
    let head = text.get(..body_at)?;
    let rest = text.get(body_at..)?;
    has_entries.then(|| format!("{head}\n## {next} — {date}\n{rest}"))
}

fn write(rel: &str, text: &str) -> Result<(), Failure> {
    write_atomic(&root().join(rel), text.as_bytes())
        .map_err(|error| fail(&format!("cannot write {rel}: {error}")))
}

fn git(args: &[&str]) -> Result<(), Failure> {
    run_cmd(GATE, cmd("git", args).current_dir(root()))
}

/// Runs the command.
pub(crate) fn run(args: &[String]) -> Result<(), Failure> {
    let [next] = args else {
        return Err(fail("usage: cargo xtask bump X.Y.Z"));
    };
    let wanted = parse_version(next).ok_or_else(|| fail("the version must be X.Y.Z"))?;
    let status = capture(
        GATE,
        cmd("git", &["status", "--porcelain"]).current_dir(root()),
    )?;
    if !status.trim().is_empty() {
        return Err(fail("commit or stash your changes first"));
    }
    let (current, cargo_toml) =
        set_cargo(&read(GATE, CARGO)?, next).ok_or_else(|| fail("no workspace version"))?;
    if parse_version(&current).is_none_or(|old| wanted <= old) {
        return Err(fail(&format!("{next} must be above {current}")));
    }
    let tauri = set_tauri(&read(GATE, TAURI)?, &current, next)
        .ok_or_else(|| fail("tauri.conf.json does not hold the same version"))?;
    let changelog = cut_changelog(&read(GATE, CHANGELOG)?, next, &today_string())
        .ok_or_else(|| fail("add entries under `## Unreleased` in CHANGELOG.md first"))?;
    write(CARGO, &cargo_toml)?;
    write(TAURI, &tauri)?;
    write(CHANGELOG, &changelog)?;
    run_cmd(
        GATE,
        cargo(&["update", "--workspace", "--offline"]).current_dir(root()),
    )?;
    git(&["switch", "--quiet", "--create", &format!("release/v{next}")])?;
    git(&["add", CARGO, "Cargo.lock", TAURI, CHANGELOG])?;
    git(&[
        "commit",
        "--quiet",
        "-m",
        &format!("chore(release): v{next}"),
    ])?;
    say(&format!(
        "✓ v{next} committed on branch release/v{next}. Publish it with:"
    ));
    say(&format!("    git push -u origin release/v{next}"));
    say("then open the pull request and merge it once green: that tags and releases.");
    Ok(())
}
