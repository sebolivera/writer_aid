//! `import.from_folder`: reads an export folder's Markdown files and manifest into memory.
//!
//! Only `.md` files and the root manifest are read; hidden entries (`.obsidian/`, the export
//! marker) and links are passed over. Nothing is written anywhere: the workspace stores
//! what it imports through the encrypted vault.

use std::fs;
use std::path::Path;

use wa_domain::{MANIFEST_FILE, MARKS_FILE, SkippedFile};

use crate::error::AppError;

/// Files read in one import, at most.
const MAX_FILES: usize = 20_000;
/// Size of one file read, at most.
const MAX_FILE_BYTES: u64 = 16 * 1024 * 1024;
/// Size of all files read in one import, at most.
const MAX_TOTAL_BYTES: u64 = 512 * 1024 * 1024;
/// How deep folders are followed.
const MAX_DEPTH: usize = 32;

/// What a folder held: files as relative `/` paths and text, and the files left out.
#[derive(Debug, Default)]
pub(crate) struct Folder {
    /// Readable files.
    pub(crate) files: Vec<(String, String)>,
    /// Files that could not be read, with fixed-word reasons.
    pub(crate) skipped: Vec<SkippedFile>,
    /// Bytes read so far.
    bytes: u64,
}

/// Reads the export at `root`, which must be a folder.
pub(crate) fn read_folder(root: &Path) -> Result<Folder, AppError> {
    read_within(root, MAX_TOTAL_BYTES)
}

/// Reads the export at `root`; refuses it if its files hold more than `max_total` bytes.
fn read_within(root: &Path, max_total: u64) -> Result<Folder, AppError> {
    if !fs::symlink_metadata(root).is_ok_and(|meta| meta.is_dir()) {
        return Err(AppError::invalid("choose a folder that holds an export"));
    }
    let mut folder = Folder::default();
    let mut todo = vec![(root.to_path_buf(), String::new(), 0_usize)];
    while let Some((dir, prefix, depth)) = todo.pop() {
        let mut entries: Vec<fs::DirEntry> = fs::read_dir(&dir)?.filter_map(Result::ok).collect();
        entries.sort_by_key(fs::DirEntry::file_name);
        for entry in entries {
            let Some(name) = entry.file_name().to_str().map(str::to_owned) else {
                continue;
            };
            let Ok(kind) = entry.file_type() else {
                continue;
            };
            let relative = format!("{prefix}{name}");
            if name.starts_with('.') || kind.is_symlink() {
                continue;
            }
            if kind.is_dir() && depth < MAX_DEPTH {
                todo.push((entry.path(), format!("{relative}/"), depth + 1));
            } else if !kind.is_dir() && wanted(&relative) {
                read_one(&mut folder, &entry.path(), relative, max_total)?;
            }
        }
    }
    Ok(folder)
}

/// Whether an import reads this file.
fn wanted(relative: &str) -> bool {
    relative == MANIFEST_FILE
        || relative == MARKS_FILE
        || Path::new(relative)
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("md"))
}

fn read_one(
    folder: &mut Folder,
    path: &Path,
    relative: String,
    max_total: u64,
) -> Result<(), AppError> {
    if folder.files.len() >= MAX_FILES {
        return Err(AppError::invalid(
            "that folder holds too many files to import",
        ));
    }
    let too_big = fs::metadata(path).map_or(true, |meta| meta.len() > MAX_FILE_BYTES);
    let reason = if too_big {
        "the file is too large"
    } else {
        match fs::read(path).map(String::from_utf8) {
            Ok(Ok(text)) => {
                folder.bytes = folder
                    .bytes
                    .saturating_add(u64::try_from(text.len()).unwrap_or(u64::MAX));
                if folder.bytes > max_total {
                    return Err(AppError::invalid(
                        "that folder holds too much text to import at once",
                    ));
                }
                folder.files.push((relative, text));
                return Ok(());
            },
            Ok(Err(_)) => "the file is not UTF-8 text",
            Err(_) => "the file could not be read",
        }
    };
    folder.skipped.push(SkippedFile {
        file: relative,
        reason: reason.to_owned(),
    });
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{read_folder, read_within};

    #[test]
    fn reads_markdown_and_the_manifest_only() {
        let dir = tempfile::tempdir().unwrap();
        let write = |path: &str, bytes: &[u8]| {
            wa_vault::fsx::write_atomic(&dir.path().join(path), bytes).unwrap();
        };
        write("writer-aid-export.json", b"{}");
        write("Manuscript/01 A.md", b"a");
        write("Manuscript/01 A.snapshots/01 S.md", b"s");
        write(".obsidian/app.md", b"hidden");
        write("notes.txt", b"other");
        write("Bad.md", &[0xFF, 0xFE]);
        let folder = read_folder(dir.path()).unwrap();
        let mut names: Vec<&str> = folder.files.iter().map(|(name, _)| name.as_str()).collect();
        names.sort_unstable();
        assert_eq!(
            names,
            [
                "Manuscript/01 A.md",
                "Manuscript/01 A.snapshots/01 S.md",
                "writer-aid-export.json"
            ],
            "only what an import reads"
        );
        assert_eq!(folder.skipped.len(), 1, "named");
        assert_eq!(folder.skipped[0].file, "Bad.md", "by its path");
        assert!(
            read_folder(&dir.path().join("Bad.md")).is_err(),
            "a file is not a folder"
        );
    }

    #[test]
    fn a_folder_too_large_in_total_is_refused() {
        let dir = tempfile::tempdir().unwrap();
        for name in ["a.md", "b.md"] {
            wa_vault::fsx::write_atomic(&dir.path().join(name), &[b'x'; 10]).unwrap();
        }
        assert!(read_within(dir.path(), 20).is_ok(), "at the limit");
        assert!(read_within(dir.path(), 19).is_err(), "over it");
    }
}
