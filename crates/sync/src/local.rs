//! The device's working copy: finding, hashing, reading and replacing synced files.

use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::Path;

use wa_vault::fsx::{read_optional, remove_optional, write_atomic};

use crate::encode::content_hash;
use crate::error::SyncError;
use crate::layout;

/// Content hashes of every synced file under `root`, by vault path.
pub(crate) fn scan(root: &Path) -> Result<BTreeMap<String, String>, SyncError> {
    let mut found = BTreeMap::new();
    record(root, layout::HEADER, &mut found)?;
    for dir in layout::DIRS {
        let folder = root.join(dir);
        let entries = match fs::read_dir(&folder) {
            Ok(entries) => entries,
            Err(err) if err.kind() == io::ErrorKind::NotFound => continue,
            Err(err) => return Err(SyncError::io(&folder, err)),
        };
        for entry in entries {
            let entry = entry.map_err(|err| SyncError::io(&folder, err))?;
            let kind = entry
                .file_type()
                .map_err(|err| SyncError::io(&entry.path(), err))?;
            let Ok(name) = entry.file_name().into_string() else {
                continue;
            };
            let path = format!("{dir}/{name}");
            if !kind.is_dir() && layout::is_synced(&path) {
                record(root, &path, &mut found)?;
            }
        }
    }
    Ok(found)
}

fn record(root: &Path, path: &str, found: &mut BTreeMap<String, String>) -> Result<(), SyncError> {
    if let Some(bytes) = read(root, path)? {
        found.insert(path.to_owned(), content_hash(&bytes));
    }
    Ok(())
}

/// Reads a synced file; `None` when it does not exist.
pub(crate) fn read(root: &Path, path: &str) -> Result<Option<Vec<u8>>, SyncError> {
    let file = layout::local_file(root, path);
    read_optional(&file).map_err(|err| SyncError::io(&file, err))
}

/// Replaces a synced file atomically.
pub(crate) fn write(root: &Path, path: &str, bytes: &[u8]) -> Result<(), SyncError> {
    let file = layout::local_file(root, path);
    write_atomic(&file, bytes).map_err(|err| SyncError::io(&file, err))
}

/// Deletes a synced file; succeeds if it is already gone.
pub(crate) fn remove(root: &Path, path: &str) -> Result<(), SyncError> {
    let file = layout::local_file(root, path);
    remove_optional(&file).map_err(|err| SyncError::io(&file, err))
}
