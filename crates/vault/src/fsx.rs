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
    let (parent, temp_path) = write_temp(path, bytes, ".tmp-write", Folders::Shared)?;
    fs::rename(&temp_path, path)?;
    sync_folder(parent)
}

/// Like [`write_atomic`], but never creates a folder: fails if the parent is missing.
///
/// # Errors
/// Returns the underlying I/O error; the previous file (if any) is untouched.
pub fn write_existing(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let (parent, temp_path) = write_temp(path, bytes, ".tmp-write", Folders::Existing)?;
    fs::rename(&temp_path, path)?;
    sync_folder(parent)
}

/// Like [`write_atomic`], but only if `path` does not exist yet: of several concurrent
/// callers, in any process, exactly one succeeds.
///
/// The check and the rename happen under a lock on the folder, which the system drops when
/// the process ends, so a crash leaves at most a temp file. No hard link: Android forbids
/// them. Without folder locks (some network file systems) it fails and writes nothing.
///
/// # Errors
/// [`io::ErrorKind::AlreadyExists`] if `path` exists; other I/O errors.
pub fn write_new(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let parent = parent_of(path)?;
    make_folders(parent, Folders::Shared)?;
    let folder = File::open(parent)?;
    folder.lock()?;
    if fs::symlink_metadata(path).is_ok() {
        return Err(io::ErrorKind::AlreadyExists.into());
    }
    let (_parent, temp_path) = write_temp(path, bytes, ".tmp-new", Folders::Existing)?;
    fs::rename(&temp_path, path)?;
    folder.sync_all()
}

/// Like [`write_atomic`], but on Unix only the owner may read the file (0600) and the
/// folders it creates (0700). For plain text the writer asked for, such as an export.
///
/// # Errors
/// Returns the underlying I/O error; the previous file (if any) is untouched.
pub fn write_private(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let (parent, temp_path) = write_temp(path, bytes, ".tmp-write", Folders::Private)?;
    fs::rename(&temp_path, path)?;
    sync_folder(parent)
}

/// How a write treats missing folders, and who may read what it creates.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Folders {
    /// Created with the default permissions.
    Shared,
    /// Created, like the file, for the owner only.
    Private,
    /// Never created.
    Existing,
}

/// Writes and syncs `bytes` to a temp file next to `path`.
fn write_temp<'a>(
    path: &'a Path,
    bytes: &[u8],
    suffix: &str,
    mode: Folders,
) -> io::Result<(&'a Path, PathBuf)> {
    let parent = parent_of(path)?;
    make_folders(parent, mode)?;
    let mut options = OpenOptions::new();
    #[cfg(unix)]
    if mode == Folders::Private {
        use std::os::unix::fs::OpenOptionsExt as _;
        options.mode(0o600);
    }
    let file_name = path
        .file_name()
        .ok_or_else(|| io::Error::other("path has no file name"))?;
    let mut temp_name = file_name.to_os_string();
    temp_name.push(suffix);
    let temp_path = parent.join(temp_name);
    if mode == Folders::Private {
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

fn parent_of(path: &Path) -> io::Result<&Path> {
    path.parent()
        .ok_or_else(|| io::Error::other("path has no parent folder"))
}

/// Creates `parent` if it is missing and `mode` allows it.
fn make_folders(parent: &Path, mode: Folders) -> io::Result<()> {
    let mut folders = fs::DirBuilder::new();
    folders.recursive(true);
    #[cfg(unix)]
    if mode == Folders::Private {
        use std::os::unix::fs::DirBuilderExt as _;
        folders.mode(0o700);
    }
    if mode != Folders::Existing && !parent.is_dir() {
        folders.create(parent)?;
        parent.parent().map_or(Ok(()), sync_folder)?;
    }
    Ok(())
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
mod tests;
