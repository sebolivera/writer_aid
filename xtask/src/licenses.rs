//! `cargo xtask licenses`: the open-source license notices shipped with the app.
//!
//! Writes `crates/ui/vendor/third-party-licenses.txt` (gitignored; Trunk copies it into
//! the UI, Settings shows it) from the crates the app links, the editor's npm packages,
//! the fonts, the icons and the spelling dictionaries. `cargo xtask editor`, Trunk's
//! pre-build hook, runs it too.

use crate::failure::Failure;
use crate::licenses_text::{APACHE_2, Component, group, render};
use crate::util::{capture, cmd, root, run as run_cmd, say, write_atomic};
use crate::{licenses_cargo, licenses_npm};

const GATE: &str = "licenses";
/// Where the file is written, relative to the repository root.
const OUTPUT: &str = "crates/ui/vendor/third-party-licenses.txt";
const FONTS: &str = "crates/ui/assets/fonts";
const DICTIONARIES: &str = "crates/ui/assets/dict";

/// `AtkinsonHyperlegibleMono` → `Atkinson Hyperlegible Mono`.
fn spaced(name: &str) -> String {
    let mut out = String::new();
    for c in name.chars() {
        if c.is_ascii_uppercase() && !out.is_empty() {
            out.push(' ');
        }
        out.push(c);
    }
    out
}

/// The fonts (their OFL texts sit next to them) and the Material Symbols icons.
fn assets() -> Result<Vec<Component>, Failure> {
    let fail = |error: std::io::Error| Failure::new(GATE, &format!("{FONTS}: {error}"));
    let mut found = Vec::new();
    for entry in std::fs::read_dir(root().join(FONTS)).map_err(fail)? {
        let path = entry.map_err(fail)?.path();
        let name = path.file_name().map(|n| n.to_string_lossy().into_owned());
        let font = name
            .as_deref()
            .and_then(|n| n.strip_prefix("OFL-")?.strip_suffix(".txt"));
        if let Some(font) = font {
            found.push(Component {
                label: format!("{} (font)", spaced(font)),
                texts: vec![std::fs::read_to_string(&path).map_err(fail)?],
            });
        }
    }
    found.push(Component {
        label: "Material Symbols (icons)".to_owned(),
        texts: vec![APACHE_2.to_owned()],
    });
    found.extend(dictionaries()?);
    Ok(found)
}

/// The spelling dictionaries: one `LICENSE-<name>.txt` beside each.
fn dictionaries() -> Result<Vec<Component>, Failure> {
    let fail = |error: std::io::Error| Failure::new(GATE, &format!("{DICTIONARIES}: {error}"));
    let mut found = Vec::new();
    for entry in std::fs::read_dir(root().join(DICTIONARIES)).map_err(fail)? {
        let path = entry.map_err(fail)?.path();
        let name = path.file_name().map(|n| n.to_string_lossy().into_owned());
        let dictionary = name
            .as_deref()
            .and_then(|n| n.strip_prefix("LICENSE-")?.strip_suffix(".txt"));
        if let Some(dictionary) = dictionary {
            found.push(Component {
                label: format!("{dictionary} (spelling dictionary)"),
                texts: vec![std::fs::read_to_string(&path).map_err(fail)?],
            });
        }
    }
    found.sort_by(|a, b| a.label.cmp(&b.label));
    Ok(found)
}

/// The rendered file, from the tools' output.
fn generate() -> Result<String, Failure> {
    let fail = |error: String| Failure::new(GATE, &error);
    let metadata = capture(
        GATE,
        &mut cmd(
            "cargo",
            &["metadata", "--locked", "--offline", "--format-version", "1"],
        ),
    )?;
    let metadata = serde_json::from_str(&metadata)
        .map_err(|error| fail(format!("cargo metadata: {error}")))?;
    let (mut components, mpl) = licenses_cargo::components(&metadata).map_err(fail)?;
    let npm = capture(
        GATE,
        &mut cmd(
            "pnpm",
            &["--dir", "editor", "licenses", "list", "--prod", "--json"],
        ),
    )?;
    components.extend(licenses_npm::components(&npm).map_err(fail)?);
    components.extend(assets()?);
    let groups = group(&components);
    Ok(render(components.len(), &mpl, &groups))
}

/// Fails when the text names a local path, which could carry a user name.
fn check_private(text: &str) -> Result<(), Failure> {
    let home = std::env::home_dir().map_or_else(String::new, |home| home.display().to_string());
    let repo = root().to_string_lossy().into_owned();
    let leaks = [home.as_str(), repo.as_str()]
        .iter()
        .any(|path| path.len() > 1 && text.contains(path));
    if leaks {
        return Err(Failure::new(GATE, "the output names a local path"));
    }
    Ok(())
}

/// Writes the notices file (the editor's `node_modules` must be installed).
pub(crate) fn build() -> Result<(), Failure> {
    let text = generate()?;
    check_private(&text)?;
    let target = root().join(OUTPUT);
    let fail = |error: std::io::Error| Failure::new(GATE, &format!("writing {OUTPUT}: {error}"));
    if let Some(parent) = target.parent() {
        std::fs::create_dir_all(parent).map_err(fail)?;
    }
    write_atomic(&target, text.as_bytes()).map_err(fail)?;
    say(&format!(
        "✓ license notices written to {OUTPUT} ({} KiB)",
        text.len() / 1024
    ));
    Ok(())
}

/// Runs the command: installs the editor's packages, then writes the file.
pub(crate) fn run(_args: &[String]) -> Result<(), Failure> {
    run_cmd(
        GATE,
        &mut cmd("pnpm", &["--dir", "editor", "install", "--frozen-lockfile"]),
    )?;
    build()
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::spaced;

    #[test]
    fn font_names_get_spaces() {
        assert_eq!(
            spaced("AtkinsonHyperlegibleMono"),
            "Atkinson Hyperlegible Mono",
            "split"
        );
        assert_eq!(spaced("Literata"), "Literata", "one word");
        assert!(
            Path::new(super::OUTPUT).starts_with("crates/ui/vendor"),
            "gitignored"
        );
    }
}
