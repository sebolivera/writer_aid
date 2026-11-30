//! The two background threads: auto-lock and the sync tick.

use std::sync::Arc;
use std::thread;
use std::time::Duration;

use crate::session::{self, SessionManager};
use crate::sync;

/// How often the idle and background timers are checked.
const LOCK_EVERY: Duration = Duration::from_secs(2);
/// How often the sync thread looks for a due round.
const SYNC_EVERY: Duration = Duration::from_secs(1);

/// Starts both threads; they end after [`SessionManager::shutdown`].
pub(crate) fn spawn(manager: &Arc<SessionManager>) {
    start("wa-auto-lock", manager, LOCK_EVERY, session::check_idle);
    start("wa-sync", manager, SYNC_EVERY, sync::tick_sync);
}

fn start(name: &str, manager: &Arc<SessionManager>, every: Duration, work: fn(&SessionManager)) {
    let manager = Arc::clone(manager);
    let started = thread::Builder::new().name(name.to_owned()).spawn(move || {
        while manager.running() {
            thread::sleep(every);
            work(&manager);
        }
    });
    if let Err(err) = started {
        log::error!("a background thread could not start: {err}");
    }
}
