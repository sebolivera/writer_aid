//! The browser demo host (feature `demo`): the synthetic workspace in memory, plus a fake
//! session, device settings and sync status, so every screen works without the app.
//!
//! The session starts unlocked; `?locked` starts it locked and `?novault` with no vault.
//! `?join=form|empty|cut|found` shows a join: its form, a remote without a vault, one cut
//! short, or the vault just found; `?join=code` waits for the code. Unlocked: `?join=lost`
//! must link Dropbox again, `?join=paused` shows sync stopped at an empty location (and
//! `?join=gone` the same during a join). `?others` shows a place that also holds a vault of
//! another version of the app, `?failed` a file the last sync could not read.
//! `?fingerprint[=on]` offers fingerprint unlock (off, or on); `?shared` holds shared text;
//! `?rekey=` previews a re-key (see [`rekey`]).
//! Any non-empty passphrase unlocks. Nothing leaves the tab.

pub mod device;
pub mod fingerprint;
pub mod rekey;
pub mod shared;
pub mod vault;

use core::future::ready;
use std::cell::RefCell;

use serde_json::Value;
use wa_api::{ApiError, DropboxStart, Request, SessionState, Settings, SyncStatus};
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
    /// Whether the faked remote holds no vault, so joining is refused.
    empty_remote: bool,
    /// The fake Dropbox sign-in waiting for its code.
    pending: Option<DropboxStart>,
    /// Fingerprint unlock: `None` hidden (desktop), else whether it is on.
    fingerprint: Option<bool>,
    /// The faked re-key.
    rekey: wa_api::RekeyStatus,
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

/// The browser demo has no native folder picker.
pub const fn has_folder_picker() -> bool {
    false
}

/// The browser demo has no native folder picker: always `None`.
pub fn pick_folder(_title: &str) -> LocalFuture<Option<String>> {
    Box::pin(ready(None))
}

/// Whether the address has `?name`.
fn flag(name: &str) -> bool {
    let search = crate::start::search();
    crate::start::pairs(&search).any(|(key, _value)| key == name)
}

/// The join state `?join=` asks to show.
pub fn preview() -> Option<String> {
    let search = crate::start::search();
    crate::start::pairs(&search)
        .find(|(key, _value)| *key == "join")
        .map(|(_key, value)| value.to_owned())
}

/// A stand-in for the shared Dropbox app's key when the address has `?dropbox=builtin`.
pub fn preview_app_key() -> Option<&'static str> {
    let search = crate::start::search();
    let builtin = crate::start::pairs(&search).any(|pair| pair == ("dropbox", "builtin"));
    builtin.then_some("writeraiddemo")
}

/// Settings of the demo device: `?folded` folds the Details panel, `?panes=wide` widens
/// the page list and the Details panel.
fn demo_settings() -> Settings {
    let mut settings = Settings::default();
    settings.layout.details_folded = flag("folded");
    if crate::start::pairs(&crate::start::search()).any(|pair| pair == ("panes", "wide")) {
        settings.layout.list_width = 400;
        settings.layout.details_width = 420;
    }
    settings
}

impl Demo {
    fn new(now: Timestamp) -> Self {
        let session = start_session();
        let preview = preview();
        let mut workspace = Workspace::demo(MemoryStore::default(), now).ok();
        if flag("asked")
            && let Some(world) = workspace.as_mut()
        {
            let _shown_anyway = world.devices().demo_asked(now);
        }
        if rekey::after()
            && let Some(world) = workspace.as_mut()
        {
            world.devices().demo_rekeyed();
        }
        Self {
            workspace,
            sync: SyncStatus {
                other_versions: flag("others"),
                failed_files: if flag("failed") {
                    vec!["pages/0000000000000000000000000z.wa".to_owned()]
                } else {
                    Vec::new()
                },
                ..device::starting_sync(session, preview.as_deref(), now)
            },
            pending: (preview.as_deref() == Some("code")).then(|| device::sign_in("preview")),
            empty_remote: preview.as_deref() == Some("empty"),
            session,
            fingerprint: fingerprint::starting(),
            rekey: rekey::starting(),
            settings: demo_settings(),
        }
    }

    fn handle(&mut self, request: &Request, now: Timestamp) -> Result<Value, ApiError> {
        if let Some(reply) = vault::answer(self, request) {
            return reply;
        }
        if let Some(reply) = device::answer(self, request, now) {
            return reply;
        }
        if let Some(reply) = fingerprint::answer(self, request) {
            return reply;
        }
        if let Some(reply) = rekey::answer(self, request) {
            return reply;
        }
        if let Some(reply) = shared::answer(self, request) {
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
    session_for(&crate::start::search())
}

/// The session a query string asks for.
fn session_for(search: &str) -> SessionState {
    let mut state = SessionState::Unlocked;
    for (key, value) in crate::start::pairs(search) {
        match key {
            "locked" => state = SessionState::Locked,
            "join" if matches!(value, "lost" | "paused") => state = SessionState::Unlocked,
            "join" if value == "found" => state = SessionState::Locked,
            "novault" | "join" => state = SessionState::NoVault,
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
        let joining = session_for("?join=cut?theme=dark");
        assert_eq!(joining, SessionState::NoVault, "joining");
        let found = session_for("?join=found");
        assert_eq!(found, SessionState::Locked, "joined");
    }
}
