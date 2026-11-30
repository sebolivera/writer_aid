//! `cargo xtask help`: list the commands.

use crate::util::say;

const COMMANDS: [(&str, &str); 16] = [
    ("help", "list commands"),
    (
        "quick",
        "fmt, budget, sizes, typos, clippy (fast pre-commit check)",
    ),
    (
        "ci [--fast]",
        "every gate CI runs; --fast skips coverage and dep-age",
    ),
    ("budget", "suppression counts against quality/budget.toml"),
    ("sizes", "file length limits from quality/limits.toml"),
    ("dep-age", "locked crates must be at least 14 days old"),
    ("commit-msg <file>", "Conventional Commits check"),
    ("editor", "build the CodeMirror island and vendor it"),
    ("demo", "serve the UI with demo data on :8080"),
    (
        "shots [--only NAME]",
        "headless screenshots from crates/ui/shots.toml",
    ),
    ("android build", "debug APK for x86_64 and aarch64"),
    ("android install", "adb install the APK"),
    (
        "android run",
        "boot the wa_phone emulator and launch the app",
    ),
    (
        "android shot NAME",
        "screenshot to target/shots/android-NAME.png",
    ),
    ("setup", "install git hooks and check tool versions"),
    ("tokens", "regenerate design tokens"),
];

/// Runs the command.
pub(crate) fn run(_args: &[String]) {
    say("cargo xtask <command>");
    for (name, about) in COMMANDS {
        say(&format!("  {name:<22} {about}"));
    }
}
