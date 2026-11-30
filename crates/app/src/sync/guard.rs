//! A remote wrapper that hands the session lock back for every remote call.

use std::cell::RefCell;
use std::sync::{Mutex, MutexGuard};

use wa_sync::{Expect, Remote, RemoteEntry, RemoteError};

use crate::load::Object;
use crate::session::{Inner, lock_mutex};

/// The session lock while the engine works on local files; `None` during remote calls.
pub(crate) type Held<'m> = RefCell<Option<MutexGuard<'m, Inner>>>;

/// Runs remote calls without the session lock and every local step of the engine with it.
///
/// UI calls never wait for the network and never write a file the engine is replacing. A
/// downloaded file is folded into the workspace before the lock is handed back, so a page
/// edited from stale memory can never overwrite it.
pub(crate) struct Guarded<'a, 'm> {
    remote: &'a mut (dyn Remote + Send),
    mutex: &'m Mutex<Inner>,
    held: &'a Held<'m>,
    fetched: Option<String>,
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
            fetched: None,
        }
    }

    /// Folds the last downloaded object into the workspace, keeping the lock.
    pub(crate) fn settle(&mut self) {
        let Some(object) = self.fetched.take().as_deref().and_then(Object::parse) else {
            return;
        };
        let mut slot = self.held.borrow_mut();
        let Some(inner) = slot.as_mut() else {
            return;
        };
        if let Some(unlocked) = inner.session.unlocked_mut()
            && !unlocked.fold(object)
        {
            log::warn!("a downloaded file could not be read and was skipped");
        }
    }

    fn outside<T>(&mut self, call: impl FnOnce(&mut (dyn Remote + Send)) -> T) -> T {
        self.settle();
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
        let found = self.outside(|remote| remote.get(path));
        if found.is_ok() {
            self.fetched = Some(path.to_owned());
        }
        found
    }

    fn put(&mut self, path: &str, bytes: &[u8], expect: &Expect) -> Result<String, RemoteError> {
        self.outside(|remote| remote.put(path, bytes, expect))
    }

    fn delete(&mut self, path: &str, rev: &str) -> Result<(), RemoteError> {
        self.outside(|remote| remote.delete(path, rev))
    }
}
