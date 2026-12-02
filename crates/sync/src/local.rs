//! The device's working copy: finding, hashing, reading and replacing synced files.

use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::Path;

use wa_vault::fsx::{read_optional, write_atomic};

use crate::encode::content_hash;
use crate::error::SyncError;
use crate::layout;

/// What a scan of the working copy found.
#[derive(Debug, Default)]
pub(crate) struct Scan {
    /// Content hashes of every readable synced file, by vault path.
    pub(crate) hashes: BTreeMap<String, String>,
    /// Synced files that could not be read, by vault path.
    pub(crate) failed: Vec<String>,
}

/// Hashes every synced file under `root`. A file that cannot be read is listed in
/// `failed`, except `vault.json`, which stops the scan.
pub(crate) fn scan(root: &Path) -> Result<Scan, SyncError> {
    let mut found = Scan::default();
    if let Some(bytes) = read(root, layout::HEADER)? {
        found
            .hashes
            .insert(layout::HEADER.to_owned(), content_hash(&bytes));
    }
    for dir in layout::DIRS {
        let folder = root.join(dir);
        let entries = match fs::read_dir(&folder) {
            Ok(entries) => entries,
            Err(err) if err.kind() == io::ErrorKind::NotFound => continue,
            Err(err) => return Err(SyncError::io(&folder, err)),
        };
        for entry in entries {
            let entry = entry.map_err(|err| SyncError::io(&folder, err))?;
            let Ok(name) = entry.file_name().into_string() else {
                continue;
            };
            let path = format!("{dir}/{name}");
            let is_dir = entry.file_type().map(|kind| kind.is_dir());
            if !layout::is_synced(&path) || matches!(is_dir, Ok(true)) {
                continue;
            }
            match is_dir.and_then(|_| read_optional(&entry.path())) {
                Ok(Some(bytes)) => {
                    found.hashes.insert(path, content_hash(&bytes));
                },
                Ok(None) => {},
                Err(_) => found.failed.push(path),
            }
        }
    }
    Ok(found)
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
