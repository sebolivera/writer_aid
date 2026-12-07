//! A device linked to the writer's own Dropbox app before the shared app existed keeps
//! that app: its `remote.json` loads unchanged, and refreshing its token names its key.

use std::collections::BTreeMap;
use std::fs;
use std::sync::{Arc, Mutex};

use wa_api::{GetSession, LockVault};
use wa_sync::dropbox::RefreshToken;
use wa_sync::{Http, HttpResponse, SyncError};
use wa_vault::fsx;

use super::join::unlock;
use super::{Device, PASSPHRASE};
use crate::fence::Fence;
use crate::sync::open_remote_with;

/// `remote.json` as v0.2 wrote it for a writer's own Dropbox app.
const STORED: &[u8] =
    br#"{"kind":"dropbox","folder":null,"app_key":"myownappkey","location":"f00d","fresh":false}"#;

/// Remembers every body it was sent and refuses them all.
#[derive(Clone, Default)]
struct Recorder(Arc<Mutex<Vec<String>>>);

impl Http for Recorder {
    fn post(
        &mut self,
        _url: &str,
        _headers: &[(&str, &str)],
        body: &[u8],
    ) -> Result<HttpResponse, SyncError> {
        let sent = String::from_utf8_lossy(body).into_owned();
        self.0
            .lock()
            .map_err(|_poisoned| SyncError::Protocol("poisoned".to_owned()))?
            .push(sent);
        Ok(HttpResponse {
            status: 400,
            headers: BTreeMap::new(),
            body: Vec::new(),
        })
    }
}

#[test]
fn a_connection_with_its_own_app_key_keeps_that_key() {
    let (device, _words) = Device::created();
    device.ask(&LockVault).unwrap();
    let path = device.manager.paths.remote();
    fsx::write_atomic(&path, STORED).unwrap();
    let device = device.restart(Fence::Dev);
    unlock(&device, PASSPHRASE).unwrap();
    let status = device.ask(&GetSession).unwrap().sync.unwrap();
    assert_eq!(
        status.app_key.as_deref(),
        Some("myownappkey"),
        "shown to the UI"
    );
    let config = device.manager.lock().remote.clone();
    assert_eq!(config.app_key.as_deref(), Some("myownappkey"), "loaded");
    assert_eq!(config.location.as_deref(), Some("f00d"), "same place");
    device.ask(&LockVault).unwrap();
    assert_eq!(fs::read(&path).unwrap(), STORED, "never rewritten");

    let recorder = Recorder::default();
    let token = RefreshToken::new("synthetic-refresh".to_owned());
    let mut remote = open_remote_with(&config, Some(&token), recorder.clone()).unwrap();
    remote.list().unwrap_err();
    let sent = recorder.0.lock().unwrap().clone();
    assert_eq!(sent.len(), 1, "one refresh: {}", sent.len());
    let refresh = sent.first().unwrap();
    assert!(refresh.contains("grant_type=refresh_token"), "a refresh");
    assert!(
        refresh.contains("client_id=myownappkey"),
        "with the stored key"
    );
}
