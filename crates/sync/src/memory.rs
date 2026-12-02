//! An in-memory remote for tests, in this crate and in others.

use std::collections::BTreeMap;
use std::fmt;

use crate::error::{RemoteError, SyncError};
use crate::remote::{Expect, Remote, RemoteEntry};

/// A failure [`MemoryRemote`] injects into a coming call.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fault {
    /// The next call fails as `Offline` and changes nothing.
    Offline,
    /// The next put or delete fails as `Conflict` and changes nothing.
    Conflict,
    /// The next put or delete takes effect but its reply is lost: the call fails as `Offline`.
    LostReply,
}

/// A [`Remote`] held in memory, with opaque revisions and injectable faults.
#[derive(Clone, Default)]
pub struct MemoryRemote {
    files: BTreeMap<String, Stored>,
    writes: u64,
    fault: Option<Fault>,
}

#[derive(Clone)]
struct Stored {
    bytes: Vec<u8>,
    rev: String,
}

impl MemoryRemote {
    /// An empty remote.
    pub fn new() -> Self {
        Self::default()
    }

    /// Makes a coming call fail as `fault` describes, replacing any pending fault.
    pub const fn fail_next(&mut self, fault: Fault) {
        self.fault = Some(fault);
    }

    /// Drops a pending fault.
    pub const fn heal(&mut self) {
        self.fault = None;
    }

    /// Writes a file directly, as another device would, and returns its new revision.
    pub fn store(&mut self, path: &str, bytes: &[u8]) -> String {
        self.writes += 1;
        let rev = format!("m{}", self.writes);
        self.files.insert(
            path.to_owned(),
            Stored {
                bytes: bytes.to_vec(),
                rev: rev.clone(),
            },
        );
        rev
    }

    /// Removes a file directly; true when it existed.
    pub fn discard(&mut self, path: &str) -> bool {
        self.files.remove(path).is_some()
    }

    /// The current content of `path`.
    pub fn content(&self, path: &str) -> Option<&[u8]> {
        self.files.get(path).map(|stored| stored.bytes.as_slice())
    }

    /// Every file with its content.
    pub fn snapshot(&self) -> BTreeMap<String, Vec<u8>> {
        self.files
            .iter()
            .map(|(path, stored)| (path.clone(), stored.bytes.clone()))
            .collect()
    }

    /// Applies a pending fault; `Ok(true)` means the write goes ahead but its reply is lost.
    fn check(&mut self, path: &str, write: bool) -> Result<bool, SyncError> {
        match self.fault {
            Some(Fault::Offline) => {
                self.fault = None;
                Err(SyncError::Offline("injected fault".to_owned()))
            },
            Some(Fault::Conflict) if write => {
                self.fault = None;
                Err(SyncError::conflict(path))
            },
            Some(Fault::LostReply) if write => {
                self.fault = None;
                Ok(true)
            },
            Some(Fault::Conflict | Fault::LostReply) | None => Ok(false),
        }
    }
}

fn lost(path: &str) -> SyncError {
    SyncError::Offline(format!("reply lost for {path}"))
}

impl fmt::Debug for MemoryRemote {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("MemoryRemote")
            .field("files", &self.files.len())
            .field("fault", &self.fault)
            .finish_non_exhaustive()
    }
}

impl Remote for MemoryRemote {
    fn list(&mut self) -> Result<Vec<RemoteEntry>, RemoteError> {
        self.check("", false)?;
        let entries = self.files.iter().map(|(path, stored)| RemoteEntry {
            path: path.clone(),
            rev: stored.rev.clone(),
            size: u64::try_from(stored.bytes.len()).unwrap_or(u64::MAX),
            unreadable: false,
        });
        Ok(entries.collect())
    }

    fn get(&mut self, path: &str) -> Result<(Vec<u8>, String), RemoteError> {
        self.check(path, false)?;
        let stored = self
            .files
            .get(path)
            .ok_or_else(|| SyncError::not_found(path))?;
        Ok((stored.bytes.clone(), stored.rev.clone()))
    }

    fn put(&mut self, path: &str, bytes: &[u8], expect: &Expect) -> Result<String, RemoteError> {
        let reply_lost = self.check(path, true)?;
        let current = self.files.get(path).map(|stored| stored.rev.as_str());
        let holds = match expect {
            Expect::Absent => current.is_none(),
            Expect::Rev(rev) => current == Some(rev.as_str()),
        };
        if !holds {
            return Err(SyncError::conflict(path));
        }
        let rev = self.store(path, bytes);
        if reply_lost { Err(lost(path)) } else { Ok(rev) }
    }

    fn delete(&mut self, path: &str, rev: &str) -> Result<(), RemoteError> {
        let reply_lost = self.check(path, true)?;
        match self.files.get(path) {
            None => return Err(SyncError::not_found(path)),
            Some(stored) if stored.rev != rev => return Err(SyncError::conflict(path)),
            Some(_) => {},
        }
        self.files.remove(path);
        if reply_lost { Err(lost(path)) } else { Ok(()) }
    }
}

#[cfg(test)]
mod tests {
    use super::{Fault, MemoryRemote};
    use crate::{Expect, Remote, SyncError, testkit};

    #[test]
    fn follows_the_remote_contract() {
        testkit::contract(&mut MemoryRemote::new());
    }

    #[test]
    fn injects_faults_once() {
        let mut remote = MemoryRemote::new();
        remote.fail_next(Fault::Offline);
        assert!(
            matches!(remote.list(), Err(SyncError::Offline(_))),
            "offline on any call"
        );
        assert!(remote.list().unwrap().is_empty(), "the fault is used up");
        remote.fail_next(Fault::Conflict);
        assert!(
            remote.list().unwrap().is_empty(),
            "conflicts wait for a write"
        );
        let refused = remote.put("vault.json", b"a", &Expect::Absent);
        assert!(
            matches!(refused, Err(SyncError::Conflict(_))),
            "write refused"
        );
        assert_eq!(remote.content("vault.json"), None, "nothing written");
        remote.fail_next(Fault::LostReply);
        let lost = remote.put("vault.json", b"a", &Expect::Absent);
        assert!(matches!(lost, Err(SyncError::Offline(_))), "reply lost");
        assert_eq!(remote.content("vault.json"), Some(&b"a"[..]), "but written");
        remote.fail_next(Fault::Offline);
        remote.heal();
        assert_eq!(remote.list().unwrap().len(), 1, "healed");
        assert!(
            format!("{remote:?}").contains("files: 1"),
            "debug shows counts only"
        );
        assert!(remote.discard("vault.json"), "discarded");
        assert!(remote.snapshot().is_empty(), "empty again");
    }
}
