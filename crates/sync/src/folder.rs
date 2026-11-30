//! A remote that is a plain folder, such as one kept in sync by Syncthing or Dropbox desktop.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use wa_vault::fsx::{read_optional, remove_optional, write_atomic};

use crate::encode::content_hash;
use crate::error::{RemoteError, SyncError};
use crate::layout;
use crate::remote::{Expect, Remote, RemoteEntry};

/// A [`Remote`] in a local folder. Revisions are SHA-256 content hashes.
///
/// Lists the folder itself and its layout folders, skipping hidden files such as
/// sync-tool temporaries. Checks of `Expect` cannot be atomic against an outside tool.
#[derive(Debug, Clone)]
pub struct FolderRemote {
    root: PathBuf,
}

impl FolderRemote {
    /// Uses `root` as the vault folder; it is created on the first write.
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    /// The file for a vault path; refuses paths that could leave the folder.
    fn file(&self, path: &str) -> Result<PathBuf, SyncError> {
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

fn collect(folder: &Path, prefix: &str, out: &mut Vec<RemoteEntry>) -> Result<(), SyncError> {
    let entries = match fs::read_dir(folder) {
        Ok(entries) => entries,
        Err(err) if err.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(err) => return Err(SyncError::io(folder, err)),
    };
    for entry in entries {
        let entry = entry.map_err(|err| SyncError::io(folder, err))?;
        let kind = entry
            .file_type()
            .map_err(|err| SyncError::io(&entry.path(), err))?;
        let Ok(name) = entry.file_name().into_string() else {
            continue;
        };
        if kind.is_dir() || name.starts_with('.') {
            continue;
        }
        let Some(bytes) = read(&entry.path())? else {
            continue;
        };
        out.push(RemoteEntry {
            path: format!("{prefix}{name}"),
            rev: content_hash(&bytes),
            size: u64::try_from(bytes.len()).unwrap_or(u64::MAX),
        });
    }
    Ok(())
}

impl Remote for FolderRemote {
    fn list(&mut self) -> Result<Vec<RemoteEntry>, RemoteError> {
        let mut entries = Vec::new();
        collect(&self.root, "", &mut entries)?;
        for dir in layout::DIRS {
            collect(&self.root.join(dir), &format!("{dir}/"), &mut entries)?;
        }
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
        write_atomic(&file, bytes).map_err(|err| SyncError::io(&file, err))?;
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
mod tests {
    use super::FolderRemote;
    use crate::encode::content_hash;
    use crate::testkit::{self, Replica, page};
    use crate::{Expect, Remote, SyncError};
    use wa_vault::fsx::write_atomic;

    #[test]
    fn follows_the_remote_contract() {
        let dir = tempfile::tempdir().unwrap();
        testkit::contract(&mut FolderRemote::new(dir.path().join("remote")));
    }

    #[test]
    fn uses_content_hashes_and_skips_hidden_and_deep_files() {
        let dir = tempfile::tempdir().unwrap();
        let mut remote = FolderRemote::new(dir.path());
        let rev = remote.put(&page(1), b"sealed", &Expect::Absent).unwrap();
        assert_eq!(rev, content_hash(b"sealed"), "revision is the content hash");
        for junk in [
            ".stignore",
            "pages/.syncthing.x.tmp",
            "pages/deep/x.wa",
            ".stfolder/x",
        ] {
            write_atomic(&dir.path().join(junk), b"junk").unwrap();
        }
        write_atomic(&dir.path().join("notes.txt"), b"other").unwrap();
        let mut paths: Vec<String> = remote.list().unwrap().into_iter().map(|e| e.path).collect();
        paths.sort();
        assert_eq!(paths, ["notes.txt".to_owned(), page(1)], "listed files");
    }

    #[test]
    fn refuses_paths_that_leave_the_folder() {
        let dir = tempfile::tempdir().unwrap();
        let mut remote = FolderRemote::new(dir.path().join("remote"));
        for path in [
            "../escape.wa",
            "/etc/passwd",
            "pages//x.wa",
            "pages\\x.wa",
            "",
        ] {
            let refused = remote.put(path, b"x", &Expect::Absent);
            assert!(
                matches!(refused, Err(SyncError::Protocol(_))),
                "{path:?} refused"
            );
        }
    }

    #[test]
    fn turns_syncthing_conflict_files_into_conflict_copies() {
        let dir = tempfile::tempdir().unwrap();
        let shared = dir.path().join("shared");
        let mut remote = FolderRemote::new(&shared);
        let mut a = Replica::new(dir.path(), "a");
        a.write(&page(1), b"ours");
        a.sync(&mut remote).unwrap();
        let shadow = format!("pages/{:026}.sync-conflict-20260102-030405-ABCDEFG.wa", 1);
        write_atomic(&shared.join(&shadow), b"theirs").unwrap();
        let report = a.sync(&mut remote).unwrap();
        assert_eq!(
            report.conflicts,
            [page(1)],
            "conflict reported for the page"
        );
        assert_eq!(
            a.kept.0,
            [(page(1), b"theirs".to_vec())],
            "theirs handed over"
        );
        assert!(!shared.join(&shadow).exists(), "conflict file removed");
        assert!(
            a.sync(&mut remote).unwrap().is_empty(),
            "nothing left to do"
        );
    }
}
