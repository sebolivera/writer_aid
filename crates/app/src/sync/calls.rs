//! Calls that configure the remote: folder, Dropbox sign-in, disconnect.
//!
//! The remote is only replaced under the round lock, with a fresh sync base: a base recorded
//! against another remote could make the engine delete local files.

use wa_api::{DropboxStart, RemoteKind, SyncStatus};
use wa_sync::dropbox::{DropboxRemote, Pkce, RefreshToken, authorize_url, exchange_code};
use wa_sync::{FolderRemote, Remote, UreqHttp};
use wa_vault::fsx;

use super::round::round;
use super::{RemoteConfig, SyncInfo, attach_token, check_remote, sync_reply, token};
use crate::error::AppError;
use crate::files;
use crate::session::{Login, SessionManager, outside_path};

/// `sync.connect_folder`: checks the folder, makes it the remote, syncs once.
pub(crate) fn connect_folder(manager: &SessionManager, path: &str) -> Result<SyncStatus, AppError> {
    let folder = outside_path(manager, path)?;
    let mut remote = FolderRemote::new(folder.clone());
    let rounds = manager.rounds();
    check_remote(&mut remote, &manager.paths.vault(), manager.fence)?;
    let config = RemoteConfig {
        kind: RemoteKind::Folder,
        folder: Some(folder),
        app_key: None,
    };
    switch(manager, config, None, Box::new(remote))?;
    log::info!("sync folder connected");
    Ok(round(manager, &rounds))
}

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
    let pkce = Pkce::new()?;
    let start = DropboxStart {
        authorize_url: authorize_url(&app_key, &pkce),
    };
    manager.lock().login = Some(Login { app_key, pkce });
    Ok(start)
}

/// `sync.dropbox_finish`: trades the code for tokens, makes Dropbox the remote, syncs once.
pub(crate) fn dropbox_finish(manager: &SessionManager, code: &str) -> Result<SyncStatus, AppError> {
    let login = manager
        .lock()
        .login
        .take()
        .ok_or_else(|| AppError::invalid("start linking Dropbox first"))?;
    let mut http = UreqHttp::new();
    let tokens = match exchange_code(&mut http, &login.app_key, code, &login.pkce) {
        Ok(tokens) => tokens,
        Err(err) => {
            let mut inner = manager.lock();
            if inner.login.is_none() {
                inner.login = Some(login);
            }
            return Err(err.into());
        },
    };
    let mut remote = DropboxRemote::new(http, &login.app_key, token::copy(&tokens.refresh));
    let rounds = manager.rounds();
    check_remote(&mut remote, &manager.paths.vault(), manager.fence)?;
    let config = RemoteConfig {
        kind: RemoteKind::Dropbox,
        folder: None,
        app_key: Some(login.app_key),
    };
    switch(manager, config, Some(tokens.refresh), Box::new(remote))?;
    log::info!("Dropbox connected");
    Ok(round(manager, &rounds))
}

/// `sync.disconnect`: stops syncing and forgets the remote and its credentials.
pub(crate) fn disconnect(manager: &SessionManager) -> Result<SyncStatus, AppError> {
    let _rounds = manager.rounds();
    forget_remote(manager, RemoteConfig::default())?;
    log::info!("sync disconnected");
    Ok(sync_reply(manager))
}

/// Makes `config` the remote, with its token and an already opened `remote`.
fn switch(
    manager: &SessionManager,
    config: RemoteConfig,
    token: Option<RefreshToken>,
    remote: Box<dyn Remote + Send>,
) -> Result<(), AppError> {
    forget_remote(manager, config)?;
    let mut guard = manager.lock();
    let inner = &mut *guard;
    inner.token = token;
    if let Some(open) = inner.session.unlocked_mut() {
        open.live = Some(remote);
    }
    attach_token(manager, inner);
    Ok(())
}

/// Saves `config` and drops everything that belonged to the previous remote.
fn forget_remote(manager: &SessionManager, config: RemoteConfig) -> Result<(), AppError> {
    let mut guard = manager.lock();
    let inner = &mut *guard;
    fsx::remove_optional(&manager.paths.sync_state())?;
    token::forget(&manager.paths)?;
    files::write_json(&manager.paths.remote(), &config)?;
    inner.remote = config;
    inner.sync = SyncInfo {
        pending_locked: inner.sync.pending_locked,
        ..SyncInfo::default()
    };
    inner.token = None;
    inner.token_sealed = false;
    if let Some(open) = inner.session.unlocked_mut() {
        open.live = None;
    }
    Ok(())
}
