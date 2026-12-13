//! The folder of a sync place that belongs to this vault format (ADR 0014).
//!
//! Format 2 keeps every file under `v2/` in the place, and every later format gets a folder
//! of its own. A build only ever lists, reads and writes inside its folder, so builds of
//! other formats never see its files, and it never touches theirs. It does notice them.
//! Format 3 keeps `v3/vault.json` and each key generation's objects in `v3/<vault id>/`
//! ([ADR 0020](../../../docs/adr/0020-passphrase-change-and-rekey.md)).

use crate::error::{RemoteError, SyncError};
use crate::layout::HEADER;
use crate::remote::{Expect, Remote, RemoteEntry};

/// The folder of format 2 in every sync place.
pub const FORMAT_DIR: &str = "v2";

/// The folder of format 3, a re-keyed vault, in every sync place.
pub const FORMAT3_DIR: &str = "v3";

/// Which part of a place a device syncs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Scope {
    /// Format 2: everything under `v2/`.
    V2,
    /// Format 3: `v3/vault.json` and the objects of one key generation, `v3/<generation>/`.
    V3(String),
}

impl Scope {
    /// The place path of the vault path `path`.
    pub fn placed(&self, path: &str) -> String {
        match self {
            Self::V2 => format!("{FORMAT_DIR}/{path}"),
            Self::V3(_) if path == HEADER => format!("{FORMAT3_DIR}/{HEADER}"),
            Self::V3(generation) => format!("{FORMAT3_DIR}/{generation}/{path}"),
        }
    }

    /// The vault path of the place path `path`, if it is in this scope.
    fn unplaced(&self, path: &str) -> Option<String> {
        match self {
            Self::V2 => path
                .strip_prefix(FORMAT_DIR)?
                .strip_prefix('/')
                .map(str::to_owned),
            Self::V3(generation) => {
                let rest = path.strip_prefix(FORMAT3_DIR)?.strip_prefix('/')?;
                if rest == HEADER {
                    return Some(HEADER.to_owned());
                }
                let rest = rest.strip_prefix(generation.as_str())?.strip_prefix('/')?;
                (rest != HEADER).then(|| rest.to_owned())
            },
        }
    }

    /// The folder of its format.
    const fn dir(&self) -> &'static str {
        match self {
            Self::V2 => FORMAT_DIR,
            Self::V3(_) => FORMAT3_DIR,
        }
    }
}

/// A remote seen through this format's folder: vault paths in, place paths out.
#[derive(Debug)]
pub struct Versioned<R> {
    inner: R,
    others: bool,
    scope: Scope,
}

impl<R: Remote> Versioned<R> {
    /// The format 2 folder of the place `inner` holds.
    pub const fn new(inner: R) -> Self {
        Self::scoped(inner, Scope::V2)
    }

    /// The part `scope` of the place `inner` holds.
    pub const fn scoped(inner: R, scope: Scope) -> Self {
        Self {
            inner,
            others: false,
            scope,
        }
    }

    /// Whether the last listing found a `vault.json` of another format: at the root of
    /// the place (format 1) or in the folder of another format. For format 3, the stub a
    /// re-key leaves in `v2/` does not count.
    pub const fn others(&self) -> bool {
        self.others
    }
}

/// The place path of the vault path `path` in format 2.
pub fn placed(path: &str) -> String {
    Scope::V2.placed(path)
}

/// Whether `folder`, a folder at the root of a place, is the folder of another format:
/// `v` or `V`, then a whole number from 1 up without leading zeros, other than ours.
/// So `V3` is one, and `v2`, `V2`, `v02`, `v2x` and `v0` are not.
pub(crate) fn other_folder(folder: &str) -> bool {
    other_folder_than(folder, FORMAT_DIR)
}

/// Whether `folder` is the folder of a format other than the one in `own`.
fn other_folder_than(folder: &str, own: &str) -> bool {
    let Some(number) = folder.strip_prefix(['v', 'V']) else {
        return false;
    };
    let whole = number.bytes().all(|byte| byte.is_ascii_digit());
    let numbered = whole && !number.is_empty() && !number.starts_with('0');
    numbered && !folder.eq_ignore_ascii_case(own)
}

/// Whether the place path `path` is the header of a vault of another format: `vault.json`
/// at the root (format 1), or in the folder of another format ([`other_folder`]).
#[cfg(test)]
pub(crate) fn other_header(path: &str) -> bool {
    other_header_than(path, FORMAT_DIR)
}

fn other_header_than(path: &str, own: &str) -> bool {
    match path.split_once('/') {
        None => path == HEADER,
        Some((folder, rest)) => rest == HEADER && other_folder_than(folder, own),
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
        let own = self.scope.dir();
        let stub = format!("{FORMAT_DIR}/{HEADER}");
        let other =
            |path: &str| other_header_than(path, own) && !(own != FORMAT_DIR && path == stub);
        self.others = listed.iter().any(|entry| other(&entry.path));
        let ours = listed.into_iter().filter_map(|entry| {
            let path = self.scope.unplaced(&entry.path)?;
            Some(RemoteEntry { path, ..entry })
        });
        Ok(ours.collect())
    }

    fn get(&mut self, path: &str) -> Result<(Vec<u8>, String), RemoteError> {
        self.inner
            .get(&self.scope.placed(path))
            .map_err(|err| unplaced(err, path))
    }

    fn put(&mut self, path: &str, bytes: &[u8], expect: &Expect) -> Result<String, RemoteError> {
        let put = self.inner.put(&self.scope.placed(path), bytes, expect);
        put.map_err(|err| unplaced(err, path))
    }

    fn delete(&mut self, path: &str, rev: &str) -> Result<(), RemoteError> {
        let deleted = self.inner.delete(&self.scope.placed(path), rev);
        deleted.map_err(|err| unplaced(err, path))
    }
}

#[cfg(test)]
mod tests;
