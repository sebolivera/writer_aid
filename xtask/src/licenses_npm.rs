//! The editor's production npm packages (bundled into `wa-editor.js`), with their texts.

use std::collections::BTreeMap;
use std::path::PathBuf;

use serde::Deserialize;

use crate::licenses_files::read_license_files;
use crate::licenses_text::{Component, fallback};

/// One entry of `pnpm licenses list --prod --json` (grouped there by license).
#[derive(Debug, Deserialize)]
struct NpmPackage {
    name: String,
    versions: Vec<String>,
    paths: Vec<PathBuf>,
    license: String,
    author: Option<String>,
}

/// Reads the output of `pnpm licenses list --prod --json` and each package's texts.
pub(crate) fn components(json: &str) -> Result<Vec<Component>, String> {
    let by_license: BTreeMap<String, Vec<NpmPackage>> =
        serde_json::from_str(json).map_err(|error| format!("pnpm licenses: {error}"))?;
    let mut components = Vec::new();
    for package in by_license.into_values().flatten() {
        for (version, path) in package.versions.iter().zip(&package.paths) {
            let label = format!("{} {version} (npm)", package.name);
            let mut texts =
                read_license_files(path, None).map_err(|error| format!("{label}: {error}"))?;
            if texts.is_empty() {
                let holders = package
                    .author
                    .clone()
                    .unwrap_or_else(|| format!("the {} authors", package.name));
                texts = fallback(&package.license, &holders)
                    .map_err(|error| format!("{label}: {error}"))?;
            }
            components.push(Component { label, texts });
        }
    }
    Ok(components)
}
