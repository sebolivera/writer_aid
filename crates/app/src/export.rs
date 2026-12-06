//! `export.to_folder`: the Markdown export written as plain files (the escape hatch).

use std::collections::BTreeSet;
use std::fs;
use std::io;
use std::path::{Component, Path, PathBuf};

use wa_domain::{ExportScope, MANIFEST_FILE};
use wa_vault::fsx;

use crate::error::AppError;

/// Marks a folder as a Writer Aid export, so a later export may write into it again.
pub(crate) const MARKER: &str = ".writer-aid-export";

const MARKER_TEXT: &[u8] =
    b"Exported by Writer Aid. These files are plain text: anyone with this folder can read them.\n";

/// Writes `files` (relative `/` paths and contents) into `folder`; returns how many it wrote.
///
/// The folder must be new, empty, or an earlier export of the same `scope`. Paths that
/// could leave it are skipped. Files of the earlier export that this one no longer has are
/// removed; the marker lists what was written. On Unix, files are 0600 and new folders 0700.
pub(crate) fn write_folder(
    folder: &Path,
    files: &[(String, String)],
    scope: &ExportScope,
) -> Result<u32, AppError> {
    check_target(folder, scope)?;
    let previous = listed(folder);
    let now: BTreeSet<&str> = files
        .iter()
        .map(|(relative, _)| relative.as_str())
        .collect();
    let both: BTreeSet<&str> = previous
        .iter()
        .map(String::as_str)
        .chain(now.iter().copied())
        .collect();
    fsx::write_private(&folder.join(MARKER), &marker(&both))?;
    let mut written: u32 = 0;
    for (relative, content) in files {
        let Some(target) = inside(folder, relative) else {
            log::warn!("export: skipped a file whose name could leave the folder");
            continue;
        };
        fsx::write_private(&target, content.as_bytes())?;
        written = written.saturating_add(1);
    }
    for stale in previous.iter().filter(|old| !now.contains(old.as_str())) {
        remove_stale(folder, stale);
    }
    fsx::write_private(&folder.join(MARKER), &marker(&now))?;
    Ok(written)
}

/// `path` with links, `.` and `..` resolved, even below folders that do not exist yet.
pub(crate) fn resolved(path: &Path) -> PathBuf {
    let mut tail = Vec::new();
    let mut head = path;
    let mut real = loop {
        if let Ok(real) = fs::canonicalize(head) {
            break real;
        }
        let mut parts = head.components();
        let Some(last) = parts.next_back() else {
            break PathBuf::new();
        };
        tail.push(last);
        head = parts.as_path();
    };
    for part in tail.iter().rev() {
        match part {
            Component::ParentDir => {
                real.pop();
            },
            Component::CurDir => {},
            Component::Normal(_) | Component::RootDir | Component::Prefix(_) => real.push(part),
        }
    }
    real
}

/// The marker text, then one exported path per line.
fn marker(paths: &BTreeSet<&str>) -> Vec<u8> {
    let mut text = MARKER_TEXT.to_vec();
    for path in paths.iter().filter(|path| !path.contains(['\n', '\r'])) {
        text.extend_from_slice(path.as_bytes());
        text.push(b'\n');
    }
    text
}

/// The paths the marker of an earlier export lists (none for older markers).
fn listed(folder: &Path) -> Vec<String> {
    let Ok(Some(bytes)) = fsx::read_optional(&folder.join(MARKER)) else {
        return Vec::new();
    };
    let text = String::from_utf8_lossy(bytes.get(MARKER_TEXT.len()..).unwrap_or_default());
    text.lines()
        .filter(|line| !line.is_empty())
        .map(str::to_owned)
        .collect()
}

/// Deletes one file of an earlier export, then the folders it leaves empty.
fn remove_stale(folder: &Path, relative: &str) {
    let Some(target) = inside(folder, relative) else {
        return;
    };
    if !fs::symlink_metadata(&target).is_ok_and(|meta| meta.is_file()) {
        return;
    }
    if let Err(err) = fsx::remove_optional(&target) {
        log::warn!("export: an old file could not be removed: {}", err.kind());
        return;
    }
    let mut parent = target.parent();
    while let Some(dir) = parent.filter(|dir| *dir != folder && dir.starts_with(folder)) {
        if fs::remove_dir(dir).is_err() {
            break;
        }
        parent = dir.parent();
    }
}

/// Accepts a missing or empty folder, or one holding an earlier export of the same scope.
fn check_target(folder: &Path, scope: &ExportScope) -> Result<(), AppError> {
    let mut entries = match fs::read_dir(folder) {
        Ok(entries) => entries,
        Err(err) if err.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(err) => return Err(err.into()),
    };
    if entries.next().is_none() {
        return Ok(());
    }
    if !folder.join(MARKER).is_file() {
        return Err(AppError::invalid(
            "that folder is not empty and holds no earlier Writer Aid export",
        ));
    }
    if earlier_scope(folder).as_ref() == Some(scope) {
        Ok(())
    } else {
        Err(AppError::invalid(
            "this folder holds a different backup; choose an empty folder",
        ))
    }
}

/// What the export in `folder` covers: its manifest's scope, or the whole vault for exports
/// made before manifests existed; `None` if the manifest cannot be read.
fn earlier_scope(folder: &Path) -> Option<ExportScope> {
    let bytes = match fsx::read_optional(&folder.join(MANIFEST_FILE)) {
        Ok(Some(bytes)) => bytes,
        Ok(None) => return Some(ExportScope::Vault),
        Err(_) => return None,
    };
    let manifest: serde_json::Value = serde_json::from_slice(&bytes).ok()?;
    serde_json::from_value(manifest.get("scope")?.clone()).ok()
}

/// `folder/relative`, or `None` if `relative` could point outside `folder`.
fn inside(folder: &Path, relative: &str) -> Option<PathBuf> {
    relative
        .split('/')
        .try_fold(folder.to_path_buf(), |path, part| {
            let plain =
                !part.is_empty() && part != "." && part != ".." && !part.contains(['\\', '\0']);
            plain.then(|| path.join(part))
        })
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use wa_domain::ExportScope;

    use super::{inside, resolved, write_folder};

    #[test]
    fn relative_paths_stay_inside() {
        let root = Path::new("/export");
        assert_eq!(
            inside(root, "Manuscript/01 Book.md").as_deref(),
            Some(Path::new("/export/Manuscript/01 Book.md")),
            "nested file"
        );
        for bad in [
            "../x.md",
            "a/../../x.md",
            "/abs.md",
            "a//b.md",
            "./x.md",
            "a\\b.md",
        ] {
            assert_eq!(inside(root, bad), None, "{bad} is refused");
        }
    }

    #[test]
    fn resolved_follows_dots_below_missing_folders() {
        let dir = tempfile::tempdir().unwrap();
        let real = std::fs::canonicalize(dir.path()).unwrap();
        let sneaky = dir
            .path()
            .join("new")
            .join("..")
            .join("other")
            .join(".")
            .join("x");
        assert_eq!(
            resolved(&sneaky),
            real.join("other").join("x"),
            "lexical below"
        );
        assert_eq!(resolved(dir.path()), real, "existing folder");
    }

    #[test]
    fn a_new_export_removes_what_the_old_one_had() {
        let dir = tempfile::tempdir().unwrap();
        let out = dir.path().join("export");
        let file = |path: &str, text: &str| (path.to_owned(), text.to_owned());
        let all = &ExportScope::Vault;
        write_folder(&out, &[file("Old/Gone.md", "a"), file("Kept.md", "b")], all).unwrap();
        wa_vault::fsx::write_atomic(&out.join("mine.txt"), b"the writer's own").unwrap();
        write_folder(&out, &[file("Kept.md", "c")], all).unwrap();
        assert!(
            !out.join("Old").exists(),
            "stale file and its folder removed"
        );
        assert_eq!(
            std::fs::read_to_string(out.join("Kept.md")).unwrap(),
            "c",
            "kept"
        );
        assert!(out.join("mine.txt").is_file(), "files it never wrote stay");
    }
}
