//! The Dropbox sign-in between opening the browser and entering the code.

use std::collections::BTreeMap;

use wa_api::{ApiError, DisconnectRemote, DropboxBegin, DropboxPending, LockVault, SessionState};
use wa_sync::{Http, HttpResponse, SyncError};

use super::join::unlock;
use super::{Device, PASSPHRASE};
use crate::error::AppError;
use crate::session::{SessionManager, check_idle};
use crate::sync::finish_with;

fn begin(device: &Device) {
    let app_key = "syntheticappkey".to_owned();
    device.ask(&DropboxBegin { app_key }).unwrap();
}

fn waits(device: &Device) -> bool {
    device.manager.lock().login.is_some()
}

/// Answers the code exchange with `status`, after `meanwhile` happened.
struct Exchange<F> {
    meanwhile: F,
    status: u16,
}

impl<F: FnMut()> Http for Exchange<F> {
    fn post(
        &mut self,
        _url: &str,
        _headers: &[(&str, &str)],
        _body: &[u8],
    ) -> Result<HttpResponse, SyncError> {
        (self.meanwhile)();
        let body = br#"{"access_token":"a","refresh_token":"r","account_id":"dbid:x"}"#;
        Ok(HttpResponse {
            status: self.status,
            headers: BTreeMap::new(),
            body: body.to_vec(),
        })
    }
}

/// Finishes the sign-in of a leaked manager, so the exchange may call back into it.
fn finish(manager: &'static SessionManager, status: u16, disconnect: bool) -> AppError {
    let meanwhile = move || {
        if disconnect {
            crate::sync::disconnect(manager).unwrap();
        }
    };
    finish_with(manager, "code", Exchange { meanwhile, status }).unwrap_err()
}

#[test]
fn a_sign_in_survives_every_lock_but_not_ten_minutes() {
    let (device, _words) = Device::created();
    begin(&device);
    device.manager.backgrounded();
    device.manager.clock.advance(61_000);
    check_idle(&device.manager);
    assert_eq!(device.state(), SessionState::Locked, "locked while away");
    assert!(waits(&device), "kept through the background lock");
    unlock(&device, PASSPHRASE).unwrap();
    device.ask(&LockVault).unwrap();
    assert!(waits(&device), "kept through a manual lock");
    device.manager.clock.advance(10 * 60_000);
    check_idle(&device.manager);
    assert!(!waits(&device), "expired");
    assert_eq!(device.ask(&DropboxPending).unwrap(), None, "start over");
}

#[test]
fn disconnecting_clears_a_sign_in() {
    let (device, _words) = Device::created();
    begin(&device);
    device.ask(&DisconnectRemote).unwrap();
    assert!(!waits(&device), "cleared");
}

#[test]
fn an_exchange_never_brings_back_a_cleared_sign_in() {
    for (status, disconnect) in [(400, false), (400, true), (200, true)] {
        let (device, _words) = Device::created();
        begin(&device);
        let manager: &'static SessionManager = Box::leak(Box::new(device.manager));
        finish(manager, status, disconnect);
        assert_eq!(manager.lock().login.is_some(), !disconnect, "{status}");
        assert!(!manager.paths.remote().is_file() || disconnect, "{status}");
        assert!(manager.lock().token.is_none(), "{status}: no token kept");
    }
}

#[test]
fn a_locked_vault_has_to_be_unlocked_before_the_code_is_used() {
    let (device, _words) = Device::created();
    begin(&device);
    device.ask(&LockVault).unwrap();
    let exchange = Exchange {
        meanwhile: || panic!("the code was used up"),
        status: 400,
    };
    let refused = finish_with(&device.manager, "code", exchange).unwrap_err();
    let locked = matches!(refused, AppError::Api(ApiError::Locked));
    assert!(locked, "{refused}");
    let start = device.ask(&DropboxPending).unwrap();
    assert!(start.is_some(), "the UI can return to entering the code");
}
