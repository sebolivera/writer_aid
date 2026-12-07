//! `cargo xtask help`: list the commands.

use crate::util::say;

const COMMANDS: [(&str, &str); 21] = [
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
    (
        "fixtures",
        "released golden fixtures equal the commit that added them (full git history)",
    ),
    ("commit-msg <file>", "Conventional Commits check"),
    (
        "editor",
        "build the CodeMirror island and vendor it with the license notices",
    ),
    (
        "licenses",
        "write the third-party license notices the UI ships",
    ),
    ("demo", "serve the UI with demo data on :8080"),
    (
        "shots [--only NAME]",
        "headless screenshots from crates/ui/shots.toml",
    ),
    ("android build", "debug APK for x86_64 and aarch64"),
    ("android install", "adb install the debug APK"),
    (
        "android release --ks PATH [--alias NAME]",
        "signed APK for real vaults: target/android/writer-aid.apk",
    ),
    ("android install-release", "adb install that signed APK"),
    (
        "android run",
        "boot the wa_phone emulator and launch the app",
    ),
    (
        "android shot NAME",
        "screenshot to target/shots/android-NAME.png",
    ),
    (
        "bump X.Y.Z",
        "set the version, close the changelog section, commit and tag a release",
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
