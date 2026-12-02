//! The Dropbox sign-in: begin, wait for the code, finish.
//!
//! Only the sign-in (app key and PKCE verifier, no token) outlives a lock, for ten minutes
//! and in memory only; the verifier is wiped when it is dropped. Finishing holds its own
//! handle and never stores it back, so a sign-in cleared meanwhile stays cleared.

use std::sync::Arc;

use wa_api::{ApiError, DropboxStart, RemoteKind, SyncStatus};
use wa_domain::Timestamp;
use wa_sync::dropbox::{DropboxRemote, Pkce, authorize_url, exchange_code};
use wa_sync::{Http, UreqHttp, content_hash};

use super::calls::adopt_during;
use super::{RemoteConfig, token};
use crate::error::AppError;
use crate::session::{Inner, Login, Session, SessionManager};

/// How long a sign-in waits for its code.
const LIFETIME_MS: i64 = 10 * 60_000;

/// `sync.dropbox_begin`: a fresh PKCE pair, kept in memory; the shell opens the page.
pub(crate) fn dropbox_begin(
    manager: &SessionManager,
    app_key: String,
) -> Result<DropboxStart, AppError> {
    let plausible = !app_key.is_empty()
        && app_key.len() <= 64
        && app_key.bytes().all(|byte| byte.is_ascii_alphanumeric());
    if !plausible {
        return Err(AppError::invalid(
            "a Dropbox app key has only letters and digits",
        ));
    }
    let login = Login {
        app_key,
        pkce: Pkce::new()?,
        started: manager.clock.now(),
    };
    let start = start_of(&login);
    manager.lock().login = Some(Arc::new(login));
    Ok(start)
}

/// `sync.dropbox_pending`: the sign-in waiting for its code, in any session state.
pub(crate) fn dropbox_pending(manager: &SessionManager) -> Option<DropboxStart> {
    let now = manager.clock.now();
    let mut inner = manager.lock();
    expire_login(&mut inner, now);
    inner.login.as_deref().map(start_of)
}

/// Drops a sign-in that waited too long, or whose clock ran backwards.
pub(crate) fn expire_login(inner: &mut Inner, now: Timestamp) {
    let expired = inner.login.as_ref().is_some_and(|login| {
        let age = now.millis().saturating_sub(login.started.millis());
        !(0..LIFETIME_MS).contains(&age)
    });
    if expired {
        inner.login = None;
    }
}

/// `sync.dropbox_finish`: trades the code for tokens, makes Dropbox the remote, syncs once.
///
/// A locked vault has to be unlocked first, so its token can be sealed at once; the code
/// is not used up. If the vault locks during the exchange, the token stays in memory until
/// it is unlocked. The code works once: after a failure past the exchange, linking starts
/// over.
pub(crate) fn dropbox_finish(manager: &SessionManager, code: &str) -> Result<SyncStatus, AppError> {
    finish_with(manager, code, UreqHttp::new())
}

/// [`dropbox_finish`] over any HTTP client.
pub(crate) fn finish_with<H: Http + Send + 'static>(
    manager: &SessionManager,
    code: &str,
    mut http: H,
) -> Result<SyncStatus, AppError> {
    let login = waiting(manager)?;
    let tokens = exchange_code(&mut http, &login.app_key, code, &login.pkce)?;
    let rounds = manager.rounds();
    claim(manager, &login)?;
    let remote = DropboxRemote::new(http, &login.app_key, token::copy(&tokens.refresh));
    let location = tokens
        .account
        .map(|account| content_hash(format!("dropbox {} {account}", login.app_key).as_bytes()));
    let config = RemoteConfig {
        kind: RemoteKind::Dropbox,
        app_key: Some(login.app_key.clone()),
        location,
        ..RemoteConfig::default()
    };
    adopt_during(
        manager,
        &rounds,
        (config, Some(tokens.refresh)),
        Box::new(remote),
    )
}

/// The sign-in to finish now.
fn waiting(manager: &SessionManager) -> Result<Arc<Login>, AppError> {
    let now = manager.clock.now();
    let mut inner = manager.lock();
    expire_login(&mut inner, now);
    let login = inner.login.clone().ok_or_else(|| {
        AppError::invalid("the Dropbox sign-in expired or was cancelled: link Dropbox again")
    })?;
    if matches!(inner.session, Session::Locked) {
        return Err(ApiError::Locked.into());
    }
    Ok(login)
}

/// Takes `login` out, unless it was cleared or replaced during the exchange. The caller
/// holds the round lock, so no disconnect can slip in between this and connecting.
fn claim(manager: &SessionManager, login: &Arc<Login>) -> Result<(), AppError> {
    let mut inner = manager.lock();
    let current = inner
        .login
        .as_ref()
        .is_some_and(|waiting| Arc::ptr_eq(waiting, login));
    if !current {
        return Err(AppError::invalid(
            "the Dropbox sign-in was cancelled meanwhile: link Dropbox again",
        ));
    }
    inner.login = None;
    Ok(())
}

fn start_of(login: &Login) -> DropboxStart {
    DropboxStart {
        authorize_url: authorize_url(&login.app_key, &login.pkce),
    }
}
