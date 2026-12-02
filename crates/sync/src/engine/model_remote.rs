//! The model's remote: cuts rounds short, swaps the header, and refuses real deletions.

use crate::layout::{self, HEADER};
use crate::testkit::Replica;
use crate::{Expect, MemoryRemote, Remote, RemoteEntry, RemoteError, SyncError};

/// A [`MemoryRemote`] that interferes between two calls of one round.
#[derive(Default)]
pub(super) struct Watched {
    /// The files.
    pub(super) inner: MemoryRemote,
    /// Offline after this many more calls.
    pub(super) calls_left: Option<usize>,
    /// Replaces the header after this many more calls; `None` once done.
    pub(super) swap: Option<(usize, &'static [u8])>,
    /// Deletions of anything but a conflict file. There must never be one.
    pub(super) deleted: Vec<String>,
}

impl Watched {
    /// Ends every outage and fault.
    pub(super) fn heal(&mut self) {
        self.inner.heal();
        self.calls_left = None;
    }

    fn tick(&mut self) -> Result<(), SyncError> {
        match &mut self.swap {
            Some((0, header)) => {
                self.inner.store(HEADER, header);
                self.swap = None;
            },
            Some((calls, _)) => *calls -= 1,
            None => {},
        }
        match &mut self.calls_left {
            Some(0) => Err(SyncError::Offline("cut".to_owned())),
            Some(left) => {
                *left -= 1;
                Ok(())
            },
            None => Ok(()),
        }
    }
}

impl Remote for Watched {
    fn list(&mut self) -> Result<Vec<RemoteEntry>, RemoteError> {
        self.tick()?;
        self.inner.list()
    }

    fn get(&mut self, path: &str) -> Result<(Vec<u8>, String), RemoteError> {
        self.tick()?;
        self.inner.get(path)
    }

    fn put(&mut self, path: &str, bytes: &[u8], expect: &Expect) -> Result<String, RemoteError> {
        self.tick()?;
        self.inner.put(path, bytes, expect)
    }

    fn delete(&mut self, path: &str, rev: &str) -> Result<(), RemoteError> {
        if layout::shadowed(path).is_none() {
            self.deleted.push(path.to_owned());
        }
        self.tick()?;
        self.inner.delete(path, rev)
    }
}

/// A round against a remote without its header: it must fail and change nothing.
pub(super) fn stopped(remote: &mut Watched, replica: &mut Replica) {
    remote.heal();
    let (here, there) = (replica.files(), remote.inner.snapshot());
    let result = replica.sync(remote);
    assert!(matches!(result, Err(SyncError::Vanished)), "{result:?}");
    assert_eq!(replica.files(), here, "local untouched");
    assert_eq!(remote.inner.snapshot(), there, "remote untouched");
}

/// A round during which the remote's header is replaced, then put back.
pub(super) fn swapped(remote: &mut Watched, replica: &mut Replica, swap: (usize, &'static [u8])) {
    remote.heal();
    let before = remote.inner.content(HEADER).map(<[u8]>::to_vec);
    remote.swap = Some(swap);
    let result = replica.sync(remote);
    let expected = matches!(
        result,
        Ok(_) | Err(SyncError::Refused | SyncError::Conflict(_))
    );
    assert!(expected, "{result:?}");
    assert_ne!(replica.read(HEADER).as_deref(), Some(swap.1), "refused");
    let happened = remote.swap.take().is_none();
    if let Some(header) = before.filter(|_| happened) {
        remote.inner.store(HEADER, &header);
    }
}
