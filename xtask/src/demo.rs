//! `cargo xtask demo`: the UI in a browser with the demo backend.

use crate::editor;
use crate::failure::Failure;
use crate::util::{cmd, root, run as run_cmd};

/// Runs the command.
pub(crate) fn run(_args: &[String]) -> Result<(), Failure> {
    editor::build()?;
    let mut trunk = cmd("trunk", &["serve", "--features", "demo", "--port", "8080"]);
    trunk.current_dir(root().join("crates/ui"));
    run_cmd("demo", &mut trunk)
}
