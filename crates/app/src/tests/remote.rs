//! A Dropbox stand-in shared by two devices: in memory, with an outage after some calls.
//! Its helpers take vault paths; the place holds them in the format folder (`v2/`).

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, PoisonError};

use wa_api::{RemoteKind, SyncStatus};
use wa_sync::dropbox::RefreshToken;
use wa_sync::{Expect, MemoryRemote, Remote, RemoteEntry, RemoteError, SyncError, placed};

use super::Device;
use crate::error::AppError;
use crate::sync::{RemoteConfig, adopt};

/// The refresh token every test link uses.
pub(crate) const TOKEN: &str = "synthetic-refresh-token-5d1f";

/// The config every test link saves, for a location nothing proves.
pub(crate) fn config() -> RemoteConfig {
    RemoteConfig {
        kind: RemoteKind::Dropbox,
        app_key: Some("syntheticappkey".to_owned()),
        ..RemoteConfig::default()
    }
}

/// Handles to one in-memory remote; clones share its files and its outage.
#[derive(Clone, Default)]
pub(crate) struct Cloud(Arc<Mutex<State>>);

#[derive(Default)]
struct State {
    files: MemoryRemote,
    calls_left: Option<usize>,
    cut_after_put: Option<String>,
}

impl Cloud {
    /// The remote goes offline after `calls` more calls.
    pub(crate) fn cut_after(&self, calls: usize) {
        self.0.lock().unwrap().calls_left = Some(calls);
    }

    /// The remote works again.
    pub(crate) fn heal(&self) {
        let mut state = self.0.lock().unwrap();
        state.calls_left = None;
        state.cut_after_put = None;
    }

    /// The remote goes offline right after a put to `path` succeeds.
    pub(crate) fn cut_after_put(&self, path: &str) {
        self.0.lock().unwrap().cut_after_put = Some(path.to_owned());
    }

    /// Every file of this format's folder, by vault path.
    pub(crate) fn files(&self) -> BTreeMap<String, Vec<u8>> {
        let all = self.0.lock().unwrap().files.snapshot();
        let prefix = placed("");
        let ours = all
            .into_iter()
            .filter_map(|(path, bytes)| Some((path.strip_prefix(&prefix)?.to_owned(), bytes)));
        ours.collect()
    }

    /// Writes a file at a vault path, as another device would.
    pub(crate) fn store(&self, path: &str, bytes: &[u8]) {
        self.0.lock().unwrap().files.store(&placed(path), bytes);
    }

    /// Writes a file at a place path, outside any format folder's helpers.
    pub(crate) fn store_raw(&self, path: &str, bytes: &[u8]) {
        self.0.lock().unwrap().files.store(path, bytes);
    }

    /// Every file of the place, by place path.
    pub(crate) fn raw(&self) -> BTreeMap<String, Vec<u8>> {
        self.0.lock().unwrap().files.snapshot()
    }

    /// Removes the file at a vault path.
    pub(crate) fn discard(&self, path: &str) {
        self.0.lock().unwrap().files.discard(&placed(path));
    }

    /// Links `device` as `sync.dropbox_finish` does once Dropbox returned its tokens.
    pub(crate) fn link(&self, device: &Device) -> Result<SyncStatus, AppError> {
        let location = Some("the same synthetic location".to_owned());
        self.link_as(
            device,
            RemoteConfig {
                location,
                ..config()
            },
        )
    }

    /// Links `device` without proof that the location is the one it knew.
    pub(crate) fn link_unverified(&self, device: &Device) -> Result<SyncStatus, AppError> {
        self.link_as(device, config())
    }

    fn link_as(&self, device: &Device, config: RemoteConfig) -> Result<SyncStatus, AppError> {
        let token = RefreshToken::new(TOKEN.to_owned());
        adopt(&device.manager, config, Some(token), Box::new(self.clone()))
    }

    fn call<T>(
        &self,
        run: impl FnOnce(&mut MemoryRemote) -> Result<T, RemoteError>,
    ) -> Result<T, RemoteError> {
        let mut state = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        match &mut state.calls_left {
            Some(0) => return Err(SyncError::Offline("synthetic outage".to_owned())),
            Some(left) => *left -= 1,
            None => {},
        }
        run(&mut state.files)
    }
}

impl Remote for Cloud {
    fn list(&mut self) -> Result<Vec<RemoteEntry>, RemoteError> {
        self.call(MemoryRemote::list)
    }

    fn get(&mut self, path: &str) -> Result<(Vec<u8>, String), RemoteError> {
        self.call(|files| files.get(path))
    }

    fn put(&mut self, path: &str, bytes: &[u8], expect: &Expect) -> Result<String, RemoteError> {
        let rev = self.call(|files| files.put(path, bytes, expect))?;
        let mut state = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if state.cut_after_put.as_deref() == Some(path) {
            state.calls_left = Some(0);
        }
        Ok(rev)
    }

    fn delete(&mut self, path: &str, rev: &str) -> Result<(), RemoteError> {
        self.call(|files| files.delete(path, rev))
    }
}
