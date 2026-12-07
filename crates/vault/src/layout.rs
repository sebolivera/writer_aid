//! Where things live inside the vault folder, and how they are listed and read.

use std::ffi::OsStr;
use std::fs::{self, File};
use std::io::{self, Read as _};
use std::path::{Path, PathBuf};

use wa_domain::Id;

use crate::envelope::ObjectKind;
use crate::error::VaultError;

/// Name of the plain JSON header at the root of the vault folder.
pub const HEADER_FILE: &str = "vault.json";

const EXTENSION: &str = ".wa";

/// Path of `vault.json` in `dir`.
pub(crate) fn header_path(dir: &Path) -> PathBuf {
    dir.join(HEADER_FILE)
}

/// Path of one object: `<folder>/<26-char id>.wa`.
pub(crate) fn object_path(
    dir: &Path,
    kind: ObjectKind,
    id: &[u8; 16],
) -> Result<PathBuf, VaultError> {
    let folder = kind.folder().ok_or(VaultError::NotStored)?;
    Ok(dir
        .join(folder)
        .join(format!("{}{EXTENSION}", Id::<()>::from_bytes(*id))))
}

/// Ids of the well-formed object files of one kind, sorted; any other file is skipped.
pub(crate) fn list(dir: &Path, kind: ObjectKind) -> Result<Vec<[u8; 16]>, VaultError> {
    let folder = dir.join(kind.folder().ok_or(VaultError::NotStored)?);
    let entries = match fs::read_dir(folder) {
        Ok(entries) => entries,
        Err(err) if err.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(err) => return Err(err.into()),
    };
    let mut ids = Vec::new();
    for entry in entries {
        let entry = entry?;
        if entry.file_type()?.is_dir() {
            continue;
        }
        if let Some(id) = parse_name(&entry.file_name()) {
            ids.push(id);
        }
    }
    ids.sort_unstable();
    Ok(ids)
}

/// Whether any synced kind has at least one object in `dir`.
pub(crate) fn has_objects(dir: &Path) -> Result<bool, VaultError> {
    for kind in ObjectKind::SYNCED {
        if !list(dir, kind)?.is_empty() {
            return Ok(true);
        }
    }
    Ok(false)
}

/// Reads a whole file of at most `max` bytes, or `None` if it does not exist.
pub(crate) fn read_limited(path: &Path, max: usize) -> Result<Option<Vec<u8>>, VaultError> {
    let file = match File::open(path) {
        Ok(file) => file,
        Err(err) if err.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(err) => return Err(err.into()),
    };
    let limit = u64::try_from(max)
        .map_err(|_err| VaultError::TooLarge)?
        .saturating_add(1);
    let mut bytes = Vec::new();
    file.take(limit).read_to_end(&mut bytes)?;
    if bytes.len() > max {
        return Err(VaultError::Damaged);
    }
    Ok(Some(bytes))
}

fn parse_name(name: &OsStr) -> Option<[u8; 16]> {
    let stem = name.to_str()?.strip_suffix(EXTENSION)?;
    Id::<()>::parse(stem).ok().map(|id| *id.as_bytes())
}

#[cfg(test)]
mod tests {
    use std::fs;

    use wa_domain::Id;

    use super::{list, object_path, read_limited};
    use crate::envelope::ObjectKind;
    use crate::error::VaultError;
    use crate::fsx::write_atomic;

    #[test]
    fn lists_only_canonical_object_files() {
        let dir = tempfile::tempdir().unwrap();
        let good = [5_u8; 16];
        let text = Id::<()>::from_bytes(good).to_string();
        let pages = dir.path().join("pages");
        write_atomic(
            &object_path(dir.path(), ObjectKind::Page, &good).unwrap(),
            b"x",
        )
        .unwrap();
        for name in [
            format!("{text}.wa.tmp-write"),
            format!("{text} (conflicted copy).wa"),
            format!("{text}.sync-conflict-20261128-120000-ABCDEFG.wa"),
            format!("{text}.txt"),
            "notes.wa".to_owned(),
        ] {
            write_atomic(&pages.join(name), b"foreign").unwrap();
        }
        // On case-insensitive disks (Windows, macOS) the upper-case name is the real file.
        if !cfg!(any(windows, target_os = "macos")) {
            let upper = format!("{}.wa", text.to_uppercase());
            write_atomic(&pages.join(upper), b"foreign").unwrap();
        }
        fs::create_dir_all(pages.join(format!("{}.wa", Id::<()>::from_bytes([6; 16])))).unwrap();
        assert_eq!(
            list(dir.path(), ObjectKind::Page).unwrap(),
            vec![good],
            "only the real one"
        );
        assert!(
            list(dir.path(), ObjectKind::Device).unwrap().is_empty(),
            "missing folder"
        );
        assert!(
            matches!(
                list(dir.path(), ObjectKind::Secret),
                Err(VaultError::NotStored)
            ),
            "no"
        );
    }

    #[test]
    fn reads_are_bounded() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("big.wa");
        write_atomic(&path, &[1; 100]).unwrap();
        assert_eq!(
            read_limited(&path, 100).unwrap().map(|b| b.len()),
            Some(100),
            "at limit"
        );
        assert!(
            matches!(read_limited(&path, 99), Err(VaultError::Damaged)),
            "over limit"
        );
        assert!(
            read_limited(&dir.path().join("none"), 9).unwrap().is_none(),
            "missing file"
        );
    }
}
