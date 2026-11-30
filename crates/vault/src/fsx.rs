//! Crash-safe file helpers: a write either fully happens or leaves the old file intact.

use std::fs::{self, File, OpenOptions};
use std::io::{self, Write as _};
use std::path::{Path, PathBuf};

/// Writes `bytes` to `path` atomically: temp file in the same folder, fsync, rename.
///
/// Parent folders are created when missing.
///
/// # Errors
/// Returns the underlying I/O error; the previous file (if any) is untouched.
pub fn write_atomic(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let (parent, temp_path) = write_temp(path, bytes, ".tmp-write", false)?;
    fs::rename(&temp_path, path)?;
    sync_folder(parent)
}

/// Like [`write_atomic`], but only if `path` does not exist yet; the check and the write
/// are one step, so of two concurrent callers exactly one succeeds.
///
/// # Errors
/// [`io::ErrorKind::AlreadyExists`] if `path` exists; other I/O errors.
pub fn write_new(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let thread = std::thread::current().id();
    let suffix = format!(".tmp-new-{}-{thread:?}", std::process::id());
    let (parent, temp_path) = write_temp(path, bytes, &suffix, false)?;
    let linked = fs::hard_link(&temp_path, path);
    let removed = fs::remove_file(&temp_path);
    linked?;
    removed?;
    sync_folder(parent)
}

/// Like [`write_atomic`], but on Unix only the owner may read the file (0600) and the
/// folders it creates (0700). For plain text the writer asked for, such as an export.
///
/// # Errors
/// Returns the underlying I/O error; the previous file (if any) is untouched.
pub fn write_private(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let (parent, temp_path) = write_temp(path, bytes, ".tmp-write", true)?;
    fs::rename(&temp_path, path)?;
    sync_folder(parent)
}

/// Writes and syncs `bytes` to a temp file next to `path`, owner-only if `private`.
fn write_temp<'a>(
    path: &'a Path,
    bytes: &[u8],
    suffix: &str,
    private: bool,
) -> io::Result<(&'a Path, PathBuf)> {
    let parent = path
        .parent()
        .ok_or_else(|| io::Error::other("path has no parent folder"))?;
    let mut folders = fs::DirBuilder::new();
    folders.recursive(true);
    let mut options = OpenOptions::new();
    #[cfg(unix)]
    if private {
        use std::os::unix::fs::{DirBuilderExt as _, OpenOptionsExt as _};
        folders.mode(0o700);
        options.mode(0o600);
    }
    folders.create(parent)?;
    let file_name = path
        .file_name()
        .ok_or_else(|| io::Error::other("path has no file name"))?;
    let mut temp_name = file_name.to_os_string();
    temp_name.push(suffix);
    let temp_path = parent.join(temp_name);
    if private {
        remove_optional(&temp_path)?;
    }
    let mut temp = options
        .write(true)
        .create(true)
        .truncate(true)
        .open(&temp_path)?;
    temp.write_all(bytes)?;
    temp.sync_all()?;
    Ok((parent, temp_path))
}

fn sync_folder(parent: &Path) -> io::Result<()> {
    if let Ok(folder) = File::open(parent) {
        folder.sync_all()?;
    }
    Ok(())
}

/// Reads a whole file, or `None` when it does not exist.
///
/// # Errors
/// Returns I/O errors other than "not found".
pub fn read_optional(path: &Path) -> io::Result<Option<Vec<u8>>> {
    match fs::read(path) {
        Ok(bytes) => Ok(Some(bytes)),
        Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(err) => Err(err),
    }
}

/// Deletes a file; succeeds if it is already gone.
///
/// # Errors
/// Returns I/O errors other than "not found".
pub fn remove_optional(path: &Path) -> io::Result<()> {
    match fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(err) => Err(err),
    }
}

#[cfg(test)]
mod tests {
    use std::io;

    use super::{read_optional, remove_optional, write_atomic, write_new};

    #[test]
    fn writes_reads_and_removes() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("nested").join("file.wa");
        write_atomic(&path, b"first").unwrap();
        write_atomic(&path, b"second").unwrap();
        assert_eq!(
            read_optional(&path).unwrap().as_deref(),
            Some(&b"second"[..]),
            "last write wins"
        );
        remove_optional(&path).unwrap();
        remove_optional(&path).unwrap();
        assert_eq!(read_optional(&path).unwrap(), None, "file is gone");
    }

    #[test]
    fn write_new_never_replaces() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("vault.json");
        write_new(&path, b"first").unwrap();
        let again = write_new(&path, b"second").unwrap_err();
        assert_eq!(again.kind(), io::ErrorKind::AlreadyExists, "refused");
        assert_eq!(
            read_optional(&path).unwrap().as_deref(),
            Some(&b"first"[..]),
            "kept"
        );
        let left = std::fs::read_dir(dir.path()).unwrap().count();
        assert_eq!(left, 1, "no temp file left behind");
    }

    #[cfg(unix)]
    #[test]
    fn private_files_and_folders_are_owner_only() {
        use std::os::unix::fs::PermissionsExt as _;
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("new").join("notes.md");
        super::write_private(&path, b"plain").unwrap();
        let mode =
            |file: &std::path::Path| std::fs::metadata(file).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode(&path), 0o600, "file");
        assert_eq!(mode(path.parent().unwrap()), 0o700, "folder");
    }
}
