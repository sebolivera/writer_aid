//! A remote that is a plain folder, such as one kept in sync by Syncthing or Dropbox desktop.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use wa_vault::fsx::{read_optional, remove_optional, write_existing};

use crate::encode::content_hash;
use crate::error::{RemoteError, SyncError};
use crate::layout;
use crate::remote::{Expect, Remote, RemoteEntry};
use crate::versioned::{FORMAT_DIR, other_header};

/// A [`Remote`] in a local folder. Revisions are SHA-256 content hashes.
///
/// Lists the folder itself, its layout folders and those of the format folder
/// ([`FORMAT_DIR`]), skipping hidden files such as sync-tool temporaries. Files it cannot
/// read are listed as unreadable; other formats' headers are listed without being read. Checks of
/// `Expect` cannot be atomic against an outside tool.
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

    /// Fails when the root folder is missing.
    fn present(&self) -> Result<(), SyncError> {
        match fs::metadata(&self.root) {
            Ok(meta) if meta.is_dir() => Ok(()),
            Ok(_) => Err(SyncError::Vanished),
            Err(err) if err.kind() == io::ErrorKind::NotFound => Err(SyncError::Vanished),
            Err(err) => Err(SyncError::io(&self.root, err)),
        }
    }

    /// The file for a vault path; refuses paths that could leave the folder.
    fn file(&self, path: &str) -> Result<PathBuf, SyncError> {
        self.present()?;
        let safe = path.split('/').all(|part| {
            !part.is_empty() && part != "." && part != ".." && !part.contains(['\\', '\0'])
        });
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

/// The headers of other formats' folders (`v1/`, `v3/`…), listed without being read.
fn other_formats(root: &Path, out: &mut Vec<RemoteEntry>) -> Result<(), SyncError> {
    let entries = fs::read_dir(root).map_err(|err| SyncError::io(root, err))?;
    for entry in entries {
        let entry = entry.map_err(|err| SyncError::io(root, err))?;
        let Ok(name) = entry.file_name().into_string() else {
            continue;
        };
        let path = format!("{name}/{}", layout::HEADER);
        if other_header(&path) && root.join(&path).is_file() {
            out.push(RemoteEntry::unreadable(path));
        }
    }
    Ok(())
}

impl Remote for FolderRemote {
    fn list(&mut self) -> Result<Vec<RemoteEntry>, RemoteError> {
        self.present()?;
        let mut entries = Vec::new();
        for prefix in [String::new(), format!("{FORMAT_DIR}/")] {
            let folder = layout::local_file(&self.root, &prefix);
            collect(&folder, &prefix, &mut entries)?;
            for dir in layout::DIRS {
                collect(&folder.join(dir), &format!("{prefix}{dir}/"), &mut entries)?;
            }
        }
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
        write_existing(&file, bytes).map_err(|err| SyncError::io(&file, err))?;
        Ok(content_hash(bytes))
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
