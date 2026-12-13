//! A remote that is a plain folder, such as one kept in sync by Syncthing or Dropbox desktop.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use wa_vault::fsx::{plain_name, read_optional, remove_optional, write_existing, write_new};

use crate::encode::content_hash;
use crate::error::{RemoteError, SyncError};
use crate::layout;
use crate::remote::{Expect, Remote, RemoteEntry};
use crate::versioned::{FORMAT_DIR, FORMAT3_DIR, other_folder};

/// A [`Remote`] in a local folder. Revisions are SHA-256 content hashes.
///
/// Lists only the format folder ([`FORMAT_DIR`]) and its layout folders, skipping hidden
/// files such as sync-tool temporaries; files it cannot read are listed as unreadable.
/// Headers of other formats are only looked for, never read, and listed as unreadable;
/// nothing else of the root or of other formats' folders is opened, and no link is followed:
/// a linked format folder is refused with [`SyncError::Protocol`], changing nothing.
/// Checks of `Expect` cannot be atomic against an outside tool.
/// The root must exist and is never created: without it every call is
/// [`SyncError::Vanished`], since it may be an unplugged drive.
#[derive(Debug, Clone)]
pub struct FolderRemote {
    root: PathBuf,
}

impl FolderRemote {
    /// Uses the existing folder `root` as the vault folder.
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    /// Fails when the root folder is missing, or when the format folder is a link.
    fn present(&self) -> Result<(), SyncError> {
        match fs::metadata(&self.root) {
            Ok(meta) if meta.is_dir() => {
                for dir in [FORMAT_DIR, FORMAT3_DIR] {
                    let linked = fs::symlink_metadata(self.root.join(dir))
                        .is_ok_and(|link| link.is_symlink());
                    if linked {
                        return Err(SyncError::Protocol(format!(
                            "{dir} is a link, which is not followed"
                        )));
                    }
                }
                Ok(())
            },
            Ok(_) => Err(SyncError::Vanished),
            Err(err) if err.kind() == io::ErrorKind::NotFound => Err(SyncError::Vanished),
            Err(err) => Err(SyncError::io(&self.root, err)),
        }
    }

    /// The file for a vault path; refuses paths that could leave the folder.
    fn file(&self, path: &str) -> Result<PathBuf, SyncError> {
        self.present()?;
        let safe = path.split('/').all(plain_name);
        if safe {
            Ok(layout::local_file(&self.root, path))
        } else {
            Err(SyncError::Protocol(format!("invalid path {path:?}")))
        }
    }
}

fn read(file: &Path) -> Result<Option<Vec<u8>>, SyncError> {
    read_optional(file).map_err(|err| SyncError::io(file, err))
}

/// Creates the folders between `root` and `file`, but never `root` itself.
fn make_parent(root: &Path, file: &Path) -> Result<(), SyncError> {
    let Some(inside) = file
        .parent()
        .and_then(|parent| parent.strip_prefix(root).ok())
    else {
        return Ok(());
    };
    let mut folder = root.to_path_buf();
    for part in inside.components() {
        folder.push(part);
        match fs::DirBuilder::new().create(&folder) {
            Err(err) if err.kind() != io::ErrorKind::AlreadyExists => {
                return Err(SyncError::io(&folder, err));
            },
            Ok(()) | Err(_) => {},
        }
    }
    Ok(())
}

/// Lists the files of `folder`. One that cannot be read is listed as unreadable.
fn collect(folder: &Path, prefix: &str, out: &mut Vec<RemoteEntry>) -> Result<(), SyncError> {
    let entries = match fs::read_dir(folder) {
        Ok(entries) => entries,
        Err(err) if err.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(err) => return Err(SyncError::io(folder, err)),
    };
    for entry in entries {
        let entry = entry.map_err(|err| SyncError::io(folder, err))?;
        let Ok(name) = entry.file_name().into_string() else {
            continue;
        };
        let is_dir = entry.file_type().map(|kind| kind.is_dir());
        if name.starts_with('.') || matches!(is_dir, Ok(true)) {
            continue;
        }
        let path = format!("{prefix}{name}");
        match is_dir.and_then(|_| read_optional(&entry.path())) {
            Ok(Some(bytes)) => out.push(RemoteEntry {
                path,
                rev: content_hash(&bytes),
                size: u64::try_from(bytes.len()).unwrap_or(u64::MAX),
                unreadable: false,
            }),
            Ok(None) => {},
            Err(_) => out.push(RemoteEntry::unreadable(path)),
        }
    }
    Ok(())
}

/// Whether `file` may be a file, without following a link to one. Only a missing file
/// or another kind of entry rules it out: one that cannot be looked at may be there.
fn plain_file(file: &Path) -> bool {
    match fs::symlink_metadata(file) {
        Ok(meta) => meta.is_file(),
        Err(err) => !matches!(
            err.kind(),
            io::ErrorKind::NotFound | io::ErrorKind::NotADirectory
        ),
    }
}

/// Format 3: `v3/vault.json` and the layout folders of every key generation in `v3/`.
fn generations(folder: &Path, out: &mut Vec<RemoteEntry>) -> Result<(), SyncError> {
    let prefix = format!("{FORMAT3_DIR}/");
    collect(folder, &prefix, out)?;
    let entries = match fs::read_dir(folder) {
        Ok(entries) => entries,
        Err(err) if err.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(err) => return Err(SyncError::io(folder, err)),
    };
    for entry in entries {
        let entry = entry.map_err(|err| SyncError::io(folder, err))?;
        let Ok(name) = entry.file_name().into_string() else {
            continue;
        };
        let real = entry.file_type().is_ok_and(|kind| kind.is_dir());
        if !real || !layout::is_generation(&name) {
            continue;
        }
        for dir in layout::DIRS {
            let inside = entry.path().join(dir);
            collect(&inside, &format!("{prefix}{name}/{dir}/"), out)?;
        }
    }
    Ok(())
}

/// The headers of other formats: `vault.json` at the root, and in other formats' folders
/// (`v1/`, `v3/`…). Looked for, never read; links are not followed.
fn other_formats(root: &Path, out: &mut Vec<RemoteEntry>) -> Result<(), SyncError> {
    if plain_file(&root.join(layout::HEADER)) {
        out.push(RemoteEntry::unreadable(layout::HEADER.to_owned()));
    }
    let entries = fs::read_dir(root).map_err(|err| SyncError::io(root, err))?;
    for entry in entries {
        let entry = entry.map_err(|err| SyncError::io(root, err))?;
        let Ok(name) = entry.file_name().into_string() else {
            continue;
        };
        let folder = entry.file_type().is_ok_and(|kind| kind.is_dir());
        let listed = name.eq_ignore_ascii_case(FORMAT3_DIR);
        if folder
            && !listed
            && other_folder(&name)
            && plain_file(&entry.path().join(layout::HEADER))
        {
            out.push(RemoteEntry::unreadable(format!(
                "{name}/{}",
                layout::HEADER
            )));
        }
    }
    Ok(())
}

impl Remote for FolderRemote {
    fn list(&mut self) -> Result<Vec<RemoteEntry>, RemoteError> {
        self.present()?;
        let mut entries = Vec::new();
        let prefix = format!("{FORMAT_DIR}/");
        let folder = self.root.join(FORMAT_DIR);
        collect(&folder, &prefix, &mut entries)?;
        for dir in layout::DIRS {
            collect(&folder.join(dir), &format!("{prefix}{dir}/"), &mut entries)?;
        }
        generations(&self.root.join(FORMAT3_DIR), &mut entries)?;
        other_formats(&self.root, &mut entries)?;
        Ok(entries)
    }

    fn get(&mut self, path: &str) -> Result<(Vec<u8>, String), RemoteError> {
        let bytes = read(&self.file(path)?)?.ok_or_else(|| SyncError::not_found(path))?;
        let rev = content_hash(&bytes);
        Ok((bytes, rev))
    }

    fn put(&mut self, path: &str, bytes: &[u8], expect: &Expect) -> Result<String, RemoteError> {
        let file = self.file(path)?;
        let current = read(&file)?.map(|old| content_hash(&old));
        let holds = match expect {
            Expect::Absent => current.is_none(),
            Expect::Rev(rev) => current.as_ref() == Some(rev),
        };
        if !holds {
            return Err(SyncError::conflict(path));
        }
        make_parent(&self.root, &file)?;
        let written = match expect {
            Expect::Absent => write_new(&file, bytes),
            Expect::Rev(_) => write_existing(&file, bytes),
        };
        match written {
            Err(err) if err.kind() == io::ErrorKind::AlreadyExists => {
                Err(SyncError::conflict(path))
            },
            Err(err) => Err(SyncError::io(&file, err)),
            Ok(()) => Ok(content_hash(bytes)),
        }
    }

    fn delete(&mut self, path: &str, rev: &str) -> Result<(), RemoteError> {
        let file = self.file(path)?;
        match read(&file)? {
            None => Err(SyncError::not_found(path)),
            Some(old) if content_hash(&old) != rev => Err(SyncError::conflict(path)),
            Some(_) => remove_optional(&file).map_err(|err| SyncError::io(&file, err)),
        }
    }
}

#[cfg(test)]
mod tests;
