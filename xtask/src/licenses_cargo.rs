//! The Rust crates the app ships, from `cargo metadata`, with their license texts.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use serde::Deserialize;

use crate::licenses_files::read_license_files;
use crate::licenses_text::{Component, fallback};

/// The workspace crates whose dependencies end up in the shipped app.
const SHIPPED: [&str; 2] = ["wa-app", "wa-ui"];

/// The parts of `cargo metadata --format-version 1` used here.
#[derive(Debug, Deserialize)]
pub(crate) struct Metadata {
    packages: Vec<Package>,
    resolve: Resolve,
}

#[derive(Debug, Deserialize)]
struct Package {
    id: String,
    name: String,
    version: String,
    license: Option<String>,
    license_file: Option<PathBuf>,
    #[serde(default)]
    authors: Vec<String>,
    manifest_path: PathBuf,
    source: Option<String>,
    targets: Vec<Target>,
}

#[derive(Debug, Deserialize)]
struct Target {
    kind: Vec<String>,
}

#[derive(Debug, Deserialize)]
struct Resolve {
    nodes: Vec<Node>,
}

#[derive(Debug, Deserialize)]
struct Node {
    id: String,
    deps: Vec<Dep>,
}

#[derive(Debug, Deserialize)]
struct Dep {
    pkg: String,
    dep_kinds: Vec<DepKind>,
}

#[derive(Debug, Deserialize)]
struct DepKind {
    kind: Option<String>,
}

impl Package {
    fn is_proc_macro(&self) -> bool {
        self.targets
            .iter()
            .any(|target| target.kind.iter().any(|kind| kind == "proc-macro"))
    }

    fn label(&self) -> String {
        format!("{} {}", self.name, self.version)
    }
}

/// Registry crates reachable from [`SHIPPED`] through normal dependencies, on any target.
/// Build and dev dependencies and proc macros run only at compile time and are left out.
fn shipped(meta: &Metadata) -> Vec<&Package> {
    let packages: BTreeMap<&str, &Package> =
        meta.packages.iter().map(|p| (p.id.as_str(), p)).collect();
    let nodes: BTreeMap<&str, &Node> = meta
        .resolve
        .nodes
        .iter()
        .map(|n| (n.id.as_str(), n))
        .collect();
    let mut stack: Vec<&str> = meta
        .packages
        .iter()
        .filter(|p| p.source.is_none() && SHIPPED.contains(&p.name.as_str()))
        .map(|p| p.id.as_str())
        .collect();
    let mut seen = BTreeSet::new();
    while let Some(id) = stack.pop() {
        if !seen.insert(id) {
            continue;
        }
        let deps = nodes.get(id).map_or(&[][..], |node| node.deps.as_slice());
        for dep in deps {
            let normal = dep.dep_kinds.iter().any(|kind| kind.kind.is_none());
            let runs = packages
                .get(dep.pkg.as_str())
                .is_some_and(|p| !p.is_proc_macro());
            if normal && runs {
                stack.push(dep.pkg.as_str());
            }
        }
    }
    let mut found: Vec<&Package> = seen
        .into_iter()
        .filter_map(|id| packages.get(id).copied())
        .filter(|p| p.source.is_some())
        .collect();
    found.sort_by(|a, b| (&a.name, &a.version).cmp(&(&b.name, &b.version)));
    found
}

/// The texts of one crate: its license files, else the standard text of its license.
fn texts(package: &Package) -> Result<Vec<String>, String> {
    let dir = package
        .manifest_path
        .parent()
        .unwrap_or_else(|| Path::new("."));
    let extra = package.license_file.as_ref().map(|file| dir.join(file));
    let found = read_license_files(dir, extra.as_deref())
        .map_err(|error| format!("{}: {error}", package.label()))?;
    if !found.is_empty() {
        return Ok(found);
    }
    let spdx = package.license.as_deref().unwrap_or_default();
    let holders = if package.authors.is_empty() {
        format!("the {} authors", package.name)
    } else {
        package.authors.join(", ")
    };
    fallback(spdx, &holders).map_err(|error| format!("{}: {error}", package.label()))
}

/// The shipped crates with their texts, and the crates.io pages of the MPL-2.0 ones.
pub(crate) fn components(meta: &Metadata) -> Result<(Vec<Component>, Vec<String>), String> {
    let mut components = Vec::new();
    let mut mpl = Vec::new();
    for package in shipped(meta) {
        if package
            .license
            .as_deref()
            .unwrap_or_default()
            .contains("MPL")
        {
            mpl.push(format!(
                "{}: https://crates.io/crates/{}/{}",
                package.label(),
                package.name,
                package.version
            ));
        }
        components.push(Component {
            label: package.label(),
            texts: texts(package)?,
        });
    }
    Ok((components, mpl))
}

#[cfg(test)]
mod tests {
    use super::{Metadata, shipped};

    const META: &str = r#"{
      "packages": [
        {"id":"app","name":"wa-app","version":"0.1.0","manifest_path":"/w/Cargo.toml","source":null,"targets":[{"kind":["bin"]}]},
        {"id":"b","name":"b","version":"2.0.0","manifest_path":"/r/b/Cargo.toml","source":"registry","targets":[{"kind":["lib"]}]},
        {"id":"a","name":"a","version":"1.0.0","manifest_path":"/r/a/Cargo.toml","source":"registry","targets":[{"kind":["lib"]}]},
        {"id":"m","name":"m","version":"1.0.0","manifest_path":"/r/m/Cargo.toml","source":"registry","targets":[{"kind":["proc-macro"]}]},
        {"id":"t","name":"t","version":"1.0.0","manifest_path":"/r/t/Cargo.toml","source":"registry","targets":[{"kind":["lib"]}]},
        {"id":"x","name":"x","version":"1.0.0","manifest_path":"/r/x/Cargo.toml","source":"registry","targets":[{"kind":["lib"]}]}
      ],
      "resolve": {"nodes": [
        {"id":"app","deps":[
          {"pkg":"b","dep_kinds":[{"kind":null}]},
          {"pkg":"m","dep_kinds":[{"kind":null}]},
          {"pkg":"t","dep_kinds":[{"kind":"dev"},{"kind":"build"}]}]},
        {"id":"b","deps":[{"pkg":"a","dep_kinds":[{"kind":null}]}]},
        {"id":"m","deps":[{"pkg":"x","dep_kinds":[{"kind":null}]}]}
      ]}
    }"#;

    #[test]
    fn only_normal_runtime_dependencies_are_listed_in_order() {
        let Ok(meta) = serde_json::from_str::<Metadata>(META) else {
            panic!("test metadata parses");
        };
        let names: Vec<&str> = shipped(&meta).iter().map(|p| p.name.as_str()).collect();
        assert_eq!(names, ["a", "b"], "no dev, build or proc-macro crates");
    }
}
