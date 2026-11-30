//! The `Remote` trait: the few operations the engine needs from a storage backend.

use crate::error::RemoteError;

/// One file as a remote lists it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RemoteEntry {
    /// Vault-relative path with `/` separators, for example `pages/<id>.wa`.
    pub path: String,
    /// Opaque revision that changes whenever the file is written.
    pub rev: String,
    /// Size in bytes.
    pub size: u64,
}

/// What a write expects to find on the remote, so nothing is ever overwritten blindly.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Expect {
    /// The file must not exist yet.
    Absent,
    /// The file must still be at this revision.
    Rev(String),
}

/// A storage backend holding one vault. Paths are vault-relative and `/`-separated.
pub trait Remote {
    /// Lists every file of the vault, including files the engine does not sync.
    ///
    /// # Errors
    /// `Offline`, `Auth`, `Protocol` or `Io`.
    fn list(&mut self) -> Result<Vec<RemoteEntry>, RemoteError>;

    /// Downloads a file together with its current revision.
    ///
    /// # Errors
    /// `NotFound` when the file does not exist; otherwise as for [`Remote::list`].
    fn get(&mut self, path: &str) -> Result<(Vec<u8>, String), RemoteError>;

    /// Writes a file if the remote still matches `expect`, and returns the new revision.
    ///
    /// # Errors
    /// `Conflict` when `expect` does not hold, in which case nothing is written.
    fn put(&mut self, path: &str, bytes: &[u8], expect: &Expect) -> Result<String, RemoteError>;

    /// Deletes a file if it is still at `rev`.
    ///
    /// # Errors
    /// `Conflict` when the file changed, `NotFound` when it is already gone.
    fn delete(&mut self, path: &str, rev: &str) -> Result<(), RemoteError>;
}
