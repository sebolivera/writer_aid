//! The browser demo host (feature `demo`): the synthetic workspace in memory, plus a fake
//! session, device settings and sync status, so every screen works without the app.
//!
//! The session starts unlocked; `?locked` starts it locked and `?novault` with no vault.
//! Any non-empty passphrase unlocks. Nothing leaves the tab.

pub mod device;
pub mod vault;

use core::future::ready;
use std::cell::RefCell;

use serde_json::Value;
use wa_api::{ApiError, Request, SessionState, Settings, SyncStatus};
use wa_domain::Timestamp;
use wa_workspace::{MemoryStore, Workspace};

use super::LocalFuture;
use crate::clock;

/// The demo's whole world: what the app and the vault would hold.
#[derive(Debug)]
pub struct Demo {
    /// The synthetic vault content; `None` if it could not be built.
    workspace: Option<Workspace<MemoryStore>>,
    /// Lifecycle of the fake vault.
    session: SessionState,
    /// This "device's" preferences.
    settings: Settings,
    /// The faked sync remote.
    sync: SyncStatus,
}

thread_local! {
    static DEMO: RefCell<Option<Demo>> = const { RefCell::new(None) };
}

/// Answers one request from the demo world, building it on first use.
pub fn send(request: &Request) -> LocalFuture<Result<Value, ApiError>> {
    let now = clock::now();
    Box::pin(ready(DEMO.with(|cell| {
        let mut slot = cell
            .try_borrow_mut()
            .map_err(|_err| ApiError::Storage("the demo is busy".to_owned()))?;
        slot.get_or_insert_with(|| Demo::new(now))
            .handle(request, now)
    })))
}

/// Opens `url` in a new browser tab.
pub fn open_url(url: &str) {
    if let Some(window) = web_sys::window() {
        let _opened = window.open_with_url_and_target(url, "_blank");
    }
}

/// The browser demo has no native folder picker.
pub const fn has_folder_picker() -> bool {
    false
}

/// The browser demo has no native folder picker: always `None`.
pub fn pick_folder(_title: &str) -> LocalFuture<Option<String>> {
    Box::pin(ready(None))
}

impl Demo {
    fn new(now: Timestamp) -> Self {
        Self {
            workspace: Workspace::demo(MemoryStore::default(), now).ok(),
            session: start_session(),
            settings: Settings::default(),
            sync: device::synced_dropbox(now),
        }
    }

    fn handle(&mut self, request: &Request, now: Timestamp) -> Result<Value, ApiError> {
        if let Some(reply) = vault::answer(self, request) {
            return reply;
        }
        if let Some(reply) = device::answer(self, request, now) {
            return reply;
        }
        match self.session {
            SessionState::Unlocked => {},
            SessionState::Locked => return Err(ApiError::Locked),
            SessionState::NoVault => return Err(ApiError::NoVault),
        }
        self.workspace
            .as_mut()
            .ok_or_else(|| ApiError::Storage("the demo world could not be built".to_owned()))?
            .handle(request, now)
    }
}

/// The session the address bar asks for: `?locked`, `?novault`, else unlocked.
fn start_session() -> SessionState {
    let search = web_sys::window()
        .and_then(|window| window.location().search().ok())
        .unwrap_or_default();
    session_for(&search)
}

/// The session a query string asks for.
fn session_for(search: &str) -> SessionState {
    let mut state = SessionState::Unlocked;
    for (key, _value) in crate::start::pairs(search) {
        match key {
            "locked" => state = SessionState::Locked,
            "novault" => state = SessionState::NoVault,
            _ => {},
        }
    }
    state
}

#[cfg(test)]
mod tests {
    use wa_api::SessionState;

    use super::session_for;

    #[test]
    fn query_picks_the_session() {
        assert_eq!(session_for(""), SessionState::Unlocked, "default");
        assert_eq!(session_for("?locked"), SessionState::Locked, "locked");
        assert_eq!(
            session_for("?locked?theme=dark"),
            SessionState::Locked,
            "sloppy"
        );
        assert_eq!(
            session_for("?theme=light&novault"),
            SessionState::NoVault,
            "no vault"
        );
    }
}
