//! The folder of a sync place that belongs to this vault format (ADR 0014).
//!
//! Format 2 keeps every file under `v2/` in the place, and every later format gets a folder
//! of its own. A build only ever lists, reads and writes inside its folder, so builds of
//! other formats never see its files, and it never touches theirs. It does notice them.

use crate::error::{RemoteError, SyncError};
use crate::layout::HEADER;
use crate::remote::{Expect, Remote, RemoteEntry};

/// The folder of this format in every sync place.
pub const FORMAT_DIR: &str = "v2";

/// A remote seen through this format's folder: vault paths in, place paths out.
#[derive(Debug)]
pub struct Versioned<R> {
    inner: R,
    others: bool,
}

impl<R: Remote> Versioned<R> {
    /// This format's folder of the place `inner` holds.
    pub const fn new(inner: R) -> Self {
        Self {
            inner,
            others: false,
        }
    }

    /// Whether the last listing found a `vault.json` of another format: at the root of
    /// the place (format 1) or in the folder of another format.
    pub const fn others(&self) -> bool {
        self.others
    }
}

/// The place path of the vault path `path`.
pub fn placed(path: &str) -> String {
    format!("{FORMAT_DIR}/{path}")
}

/// Whether `folder`, a folder at the root of a place, is the folder of another format:
/// `v` or `V`, then a whole number from 1 up without leading zeros, other than ours.
/// So `V3` is one, and `v2`, `V2`, `v02`, `v2x` and `v0` are not.
pub(crate) fn other_folder(folder: &str) -> bool {
    let Some(number) = folder.strip_prefix(['v', 'V']) else {
        return false;
    };
    let whole = number.bytes().all(|byte| byte.is_ascii_digit());
    let numbered = whole && !number.is_empty() && !number.starts_with('0');
    numbered && !folder.eq_ignore_ascii_case(FORMAT_DIR)
}

/// Whether the place path `path` is the header of a vault of another format: `vault.json`
/// at the root (format 1), or in the folder of another format ([`other_folder`]).
pub(crate) fn other_header(path: &str) -> bool {
    match path.split_once('/') {
        None => path == HEADER,
        Some((folder, rest)) => rest == HEADER && other_folder(folder),
    }
}

/// `err` about the place path of `path`, renamed to the vault path `path`, so the engine
/// can tell it is about that one file.
fn unplaced(err: RemoteError, path: &str) -> RemoteError {
    if let SyncError::Unreadable {
        reason,
        path: _place,
    } = &err
    {
        return SyncError::unreadable(path, reason);
    }
    if let SyncError::Conflict(_place) = &err {
        return SyncError::conflict(path);
    }
    if let SyncError::NotFound(_place) = &err {
        return SyncError::not_found(path);
    }
    err
}

impl<R: Remote> Remote for Versioned<R> {
    fn list(&mut self) -> Result<Vec<RemoteEntry>, RemoteError> {
        let listed = self.inner.list()?;
        self.others = listed.iter().any(|entry| other_header(&entry.path));
        let prefix = format!("{FORMAT_DIR}/");
        let ours = listed.into_iter().filter_map(|entry| {
            let path = entry.path.strip_prefix(&prefix)?.to_owned();
            Some(RemoteEntry { path, ..entry })
        });
        Ok(ours.collect())
    }

    fn get(&mut self, path: &str) -> Result<(Vec<u8>, String), RemoteError> {
        self.inner
            .get(&placed(path))
            .map_err(|err| unplaced(err, path))
    }

    fn put(&mut self, path: &str, bytes: &[u8], expect: &Expect) -> Result<String, RemoteError> {
        let put = self.inner.put(&placed(path), bytes, expect);
        put.map_err(|err| unplaced(err, path))
    }

    fn delete(&mut self, path: &str, rev: &str) -> Result<(), RemoteError> {
        let deleted = self.inner.delete(&placed(path), rev);
        deleted.map_err(|err| unplaced(err, path))
    }
}

#[cfg(test)]
mod tests {
    use super::{Versioned, other_header};
    use crate::{Expect, MemoryRemote, Remote, RemoteEntry, RemoteError, SyncError};

    /// A place that refuses every file, naming it by its place path.
    struct Refusing;

    impl Remote for Refusing {
        fn list(&mut self) -> Result<Vec<RemoteEntry>, RemoteError> {
            Ok(Vec::new())
        }

        fn get(&mut self, path: &str) -> Result<(Vec<u8>, String), RemoteError> {
            Err(SyncError::unreadable(path, "HTTP 400"))
        }

        fn put(&mut self, path: &str, _: &[u8], _: &Expect) -> Result<String, RemoteError> {
            Err(SyncError::conflict(path))
        }

        fn delete(&mut self, path: &str, _: &str) -> Result<(), RemoteError> {
            Err(SyncError::not_found(path))
        }
    }

    #[test]
    fn errors_name_vault_paths_so_one_file_can_wait() {
        let mut ours = Versioned::new(Refusing);
        let got = ours.get("pages/a.wa");
        assert!(
            matches!(&got, Err(SyncError::Unreadable { path, reason: _reason }) if path == "pages/a.wa"),
            "{got:?}"
        );
        let put = ours.put("vault.json", b"x", &Expect::Absent);
        assert!(
            matches!(&put, Err(SyncError::Conflict(path)) if path == "vault.json"),
            "{put:?}"
        );
        let gone = ours.delete("pages/a.wa", "1");
        assert!(
            matches!(&gone, Err(SyncError::NotFound(path)) if path == "pages/a.wa"),
            "{gone:?}"
        );
    }

    #[test]
    fn only_this_formats_folder_is_used_and_other_vaults_are_noticed() {
        let mut place = MemoryRemote::default();
        place.store("vault.json", b"format 1");
        place.store("pages/0000000000000000000000000a.wa", b"format 1 page");
        let mut ours = Versioned::new(&mut place);
        assert!(ours.list().unwrap().is_empty(), "nothing of ours yet");
        assert!(ours.others(), "an older vault is there");
        ours.put("vault.json", b"format 2", &Expect::Absent)
            .unwrap();
        assert_eq!(ours.get("vault.json").unwrap().0, b"format 2");
        let paths: Vec<_> = ours.list().unwrap().into_iter().map(|e| e.path).collect();
        assert_eq!(paths, ["vault.json"], "seen without the folder");
        let all = place.snapshot();
        assert_eq!(all["vault.json"], b"format 1", "untouched");
        assert_eq!(all["v2/vault.json"], b"format 2", "ours in its folder");
    }

    #[test]
    fn headers_of_other_formats_are_told_apart() {
        for other in [
            "vault.json",
            "v1/vault.json",
            "v3/vault.json",
            "V3/vault.json",
            "v10/vault.json",
        ] {
            assert!(other_header(other), "{other}");
        }
        for not in [
            "v2/vault.json",
            "V2/vault.json",
            "v2/pages/x.wa",
            "v3/pages/x.wa",
            "v2x/vault.json",
            "v02/vault.json",
            "v0/vault.json",
            "v+3/vault.json",
            "vx/vault.json",
            "v/vault.json",
            "v3/v4/vault.json",
        ] {
            assert!(!other_header(not), "{not}");
        }
    }
}
