//! Demo answers to the calls the app shell owns: settings, sync and folder export.

use serde_json::Value;
use wa_api::{
    ApiError, Call, ConnectFolder, DisconnectRemote, DropboxBegin, DropboxFinish, DropboxPending,
    DropboxStart, ExportToFolder, GetSettings, ImportFromFolder, OpenDropboxConsole, OpenLink,
    RemoteKind, Request, SessionState, SetSettings, SyncNow, SyncPhase, SyncProblem, SyncStatus,
    UnreadableVersions, decode_args, encode_reply, is_app_key,
};
use wa_domain::Timestamp;

use super::Demo;

/// What the app says when a joining device finds no vault.
const NOTHING_THERE: &str = "there is no vault there yet. On your first device, connect sync and wait until it says synced. Then check that this device uses the same Dropbox account and app, or the same folder";
/// What the app says when sync stopped before changing anything.
const PAUSED: &str = "the sync location looks empty or disconnected; nothing was changed";
/// How long ago the faked Dropbox sync finished when the demo starts.
const SYNCED_AGO_MS: i64 = 2 * 60 * 1000;

/// The demo's starting sync status: Dropbox, synced two minutes ago.
pub const fn synced_dropbox(now: Timestamp) -> SyncStatus {
    SyncStatus {
        remote: RemoteKind::Dropbox,
        phase: SyncPhase::Idle,
        pending: 0,
        conflicts: 0,
        last_success: Some(Timestamp::from_millis(
            now.millis().saturating_sub(SYNCED_AGO_MS),
        )),
        problem: None,
        other_versions: false,
        failed_files: Vec::new(),
        app_key: None,
    }
}

/// The sync status a demo in `session` starts with: none without a vault, unless
/// `?join=cut` or `?join=lost` shows a Dropbox that lost its sign-in, and `?join=paused` or
/// `?join=gone` one whose files are gone.
pub fn starting_sync(session: SessionState, preview: Option<&str>, now: Timestamp) -> SyncStatus {
    match (preview, session) {
        (Some("cut" | "lost"), _) => {},
        (Some("paused" | "gone"), _) => {
            return SyncStatus {
                phase: SyncPhase::Error(PAUSED.to_owned()),
                problem: Some(SyncProblem::LocationMissing),
                ..synced_dropbox(now)
            };
        },
        (_, SessionState::NoVault) => return idle(RemoteKind::None, None),
        (_, SessionState::Locked | SessionState::Unlocked) => return synced_dropbox(now),
    }
    SyncStatus {
        phase: SyncPhase::Error("Dropbox needs to be connected again".to_owned()),
        ..idle(RemoteKind::Dropbox, None)
    }
}

/// Connects `remote` as the app does: without a vault here, one must be there, and it arrives.
fn connect(demo: &mut Demo, remote: RemoteKind, now: Timestamp) -> Result<(), ApiError> {
    if demo.session == SessionState::NoVault {
        if demo.empty_remote {
            return Err(ApiError::Invalid(NOTHING_THERE.to_owned()));
        }
        demo.session = SessionState::Locked;
    }
    demo.pending = None;
    demo.sync = idle(remote, Some(now));
    Ok(())
}

/// Answers `request` if it is a settings, sync or folder-export call; `None` otherwise.
pub fn answer(
    demo: &mut Demo,
    request: &Request,
    now: Timestamp,
) -> Option<Result<Value, ApiError>> {
    let reply = match request.name.as_str() {
        GetSettings::NAME => encode_reply::<GetSettings>(&demo.settings),
        SetSettings::NAME => decode_args::<SetSettings>(request).and_then(|call| {
            demo.settings = call.settings;
            encode_reply::<SetSettings>(&())
        }),
        SyncNow::NAME => {
            if demo.sync.remote != RemoteKind::None {
                demo.sync.last_success = Some(now);
            }
            encode_reply::<SyncNow>(&demo.sync)
        },
        ConnectFolder::NAME => connect_folder(demo, request, now),
        DropboxBegin::NAME => dropbox_begin(demo, request),
        DropboxPending::NAME => encode_reply::<DropboxPending>(&demo.pending),
        OpenDropboxConsole::NAME | OpenLink::NAME => Err(ApiError::Unsupported(
            "the browser demo opens no pages".to_owned(),
        )),
        UnreadableVersions::NAME => encode_reply::<UnreadableVersions>(&0),
        DropboxFinish::NAME => dropbox_finish(demo, request, now),
        DisconnectRemote::NAME => {
            demo.pending = None;
            demo.sync = idle(RemoteKind::None, None);
            encode_reply::<DisconnectRemote>(&demo.sync)
        },
        ExportToFolder::NAME | ImportFromFolder::NAME => Err(ApiError::Unsupported(
            "the browser demo cannot read or write files".to_owned(),
        )),
        _ => return None,
    };
    Some(reply)
}

/// A quiet sync status for `remote`.
pub const fn idle(remote: RemoteKind, last_success: Option<Timestamp>) -> SyncStatus {
    SyncStatus {
        remote,
        phase: SyncPhase::Idle,
        pending: 0,
        conflicts: 0,
        last_success,
        problem: None,
        other_versions: false,
        failed_files: Vec::new(),
        app_key: None,
    }
}

fn connect_folder(demo: &mut Demo, request: &Request, now: Timestamp) -> Result<Value, ApiError> {
    let call = decode_args::<ConnectFolder>(request)?;
    if call.path.trim().is_empty() {
        return Err(ApiError::Invalid("the folder path is empty".to_owned()));
    }
    connect(demo, RemoteKind::Folder, now)?;
    encode_reply::<ConnectFolder>(&demo.sync)
}

/// A fake sign-in for an App key.
pub fn sign_in(key: &str) -> DropboxStart {
    DropboxStart {
        authorize_url: format!(
            "https://www.dropbox.com/oauth2/authorize?client_id={key}&response_type=code&token_access_type=offline"
        ),
    }
}

fn dropbox_begin(demo: &mut Demo, request: &Request) -> Result<Value, ApiError> {
    let call = decode_args::<DropboxBegin>(request)?;
    let key = call.app_key.trim();
    if !is_app_key(key) {
        return Err(ApiError::Invalid("the app key looks wrong".to_owned()));
    }
    let start = sign_in(key);
    demo.pending = Some(start.clone());
    encode_reply::<DropboxBegin>(&start)
}

fn dropbox_finish(demo: &mut Demo, request: &Request, now: Timestamp) -> Result<Value, ApiError> {
    let call = decode_args::<DropboxFinish>(request)?;
    if call.code.trim().is_empty() {
        return Err(ApiError::Invalid("the code is empty".to_owned()));
    }
    if demo.session == SessionState::Locked {
        return Err(ApiError::Locked);
    }
    connect(demo, RemoteKind::Dropbox, now)?;
    encode_reply::<DropboxFinish>(&demo.sync)
}
