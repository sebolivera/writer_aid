//! `cargo xtask editor`: build the CodeMirror island and vendor it into the UI, with the
//! license notices (Trunk's pre-build hook, so every UI build carries both).

use crate::failure::Failure;
use crate::licenses;
use crate::util::{cmd, root, run as run_cmd, say, write_atomic};

/// Installs, builds and copies the editor bundle, then writes the license notices.
pub(crate) fn build() -> Result<(), Failure> {
    run_cmd(
        "editor",
        &mut cmd("pnpm", &["--dir", "editor", "install", "--frozen-lockfile"]),
    )?;
    run_cmd(
        "editor",
        &mut cmd("pnpm", &["--dir", "editor", "run", "build"]),
    )?;
    let source = root().join("editor/dist/wa-editor.js");
    let target = root().join("crates/ui/vendor/wa-editor.js");
    let fail =
        |error: std::io::Error| Failure::new("editor", &format!("vendoring bundle: {error}"));
    let bytes = std::fs::read(&source).map_err(fail)?;
    if let Some(parent) = target.parent() {
        std::fs::create_dir_all(parent).map_err(fail)?;
    }
    write_atomic(&target, &bytes).map_err(fail)?;
    say("✓ editor bundle copied to crates/ui/vendor/wa-editor.js");
    licenses::build()
}

/// Runs the command.
pub(crate) fn run(_args: &[String]) -> Result<(), Failure> {
    build()
}
