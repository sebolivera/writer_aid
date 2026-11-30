//! Build script: Tauri context and the permission manifest for the app's own commands.

use std::io::Write as _;

fn main() {
    let attributes = tauri_build::Attributes::new()
        .app_manifest(tauri_build::AppManifest::new().commands(&["call"]));
    if let Err(err) = tauri_build::try_build(attributes) {
        let mut stdout = std::io::stdout().lock();
        let _reported: std::io::Result<()> =
            writeln!(stdout, "cargo::error=Tauri build setup failed: {err}");
    }
}
