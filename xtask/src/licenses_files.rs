//! License files in a package directory (Rust crate or npm package).

use std::path::Path;

/// File-name starts, lower case, of the files that carry license terms.
const PREFIXES: [&str; 5] = ["license", "licence", "copying", "copyright", "notice"];

/// Whether a file with this name carries license terms.
pub(crate) fn is_license_name(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    PREFIXES.iter().any(|prefix| lower.starts_with(prefix))
}

/// The texts of the license files at the top of `dir`, sorted by file name, plus `extra`
/// (a package's declared license file) when it lies elsewhere.
pub(crate) fn read_license_files(dir: &Path, extra: Option<&Path>) -> std::io::Result<Vec<String>> {
    let mut paths = Vec::new();
    for entry in std::fs::read_dir(dir)? {
        let entry = entry?;
        let name = entry.file_name();
        if is_license_name(&name.to_string_lossy()) && entry.path().is_file() {
            paths.push(entry.path());
        }
    }
    paths.sort();
    if let Some(extra) = extra
        && extra.is_file()
        && !paths.iter().any(|path| path == extra)
    {
        paths.push(extra.to_path_buf());
    }
    paths
        .iter()
        .map(|path| std::fs::read(path).map(|bytes| String::from_utf8_lossy(&bytes).into_owned()))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::is_license_name;

    #[test]
    fn license_files_are_recognised() {
        for name in [
            "LICENSE",
            "LICENSE-MIT",
            "licence.txt",
            "COPYING",
            "NOTICE",
            "COPYRIGHT",
        ] {
            assert!(is_license_name(name), "{name}");
        }
        for name in ["README.md", "Cargo.toml", "src"] {
            assert!(!is_license_name(name), "{name}");
        }
    }
}
