//! A remote wrapper that hands the session lock back for every remote call.

use std::cell::RefCell;
use std::sync::{Mutex, MutexGuard};

use wa_sync::{Expect, Remote, RemoteEntry, RemoteError};

use crate::session::{Inner, lock_mutex};

/// The session lock while the engine works on local files; `None` during remote calls.
pub(crate) type Held<'m> = RefCell<Option<MutexGuard<'m, Inner>>>;

/// Runs remote calls without the session lock and every local step of the engine with it.
///
/// UI calls never wait for the network and never write a file the engine is replacing. The
/// sink folds an installed file into the workspace under the same lock, so a page edited
/// from stale memory can never overwrite it.
pub(crate) struct Guarded<'a, 'm> {
    remote: &'a mut (dyn Remote + Send),
    mutex: &'m Mutex<Inner>,
    held: &'a Held<'m>,
}

impl<'a, 'm> Guarded<'a, 'm> {
    /// Wraps `remote`; `held` must hold the lock of `mutex` when the round starts.
    pub(crate) const fn new(
        remote: &'a mut (dyn Remote + Send),
        mutex: &'m Mutex<Inner>,
        held: &'a Held<'m>,
    ) -> Self {
        Self {
            remote,
            mutex,
            held,
        }
    }

    fn outside<T>(&mut self, call: impl FnOnce(&mut (dyn Remote + Send)) -> T) -> T {
        *self.held.borrow_mut() = None;
        let result = call(&mut *self.remote);
        *self.held.borrow_mut() = Some(lock_mutex(self.mutex));
        result
    }
}

impl Remote for Guarded<'_, '_> {
    fn list(&mut self) -> Result<Vec<RemoteEntry>, RemoteError> {
        self.outside(|remote| remote.list())
    }

    fn get(&mut self, path: &str) -> Result<(Vec<u8>, String), RemoteError> {
        self.outside(|remote| remote.get(path))
    }

    fn put(&mut self, path: &str, bytes: &[u8], expect: &Expect) -> Result<String, RemoteError> {
        self.outside(|remote| remote.put(path, bytes, expect))
    }

    fn delete(&mut self, path: &str, rev: &str) -> Result<(), RemoteError> {
        self.outside(|remote| remote.delete(path, rev))
    }
}
