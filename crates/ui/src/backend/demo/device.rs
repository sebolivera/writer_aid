//! Demo answers to the calls the app shell owns: settings, sync and folder export.

use serde_json::Value;
use wa_api::{
    ApiError, Call, ConnectFolder, DisconnectRemote, DropboxBegin, DropboxFinish, DropboxStart,
    ExportToFolder, GetSettings, RemoteKind, Request, SetSettings, SyncNow, SyncPhase, SyncStatus,
    decode_args, encode_reply,
};
use wa_domain::Timestamp;

use super::Demo;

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
    }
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
        DropboxBegin::NAME => dropbox_begin(request),
        DropboxFinish::NAME => dropbox_finish(demo, request, now),
        DisconnectRemote::NAME => {
            demo.sync = idle(RemoteKind::None, None);
            encode_reply::<DisconnectRemote>(&demo.sync)
        },
        ExportToFolder::NAME => Err(ApiError::Unsupported(
            "the browser demo cannot write files".to_owned(),
        )),
        _ => return None,
    };
    Some(reply)
}

const fn idle(remote: RemoteKind, last_success: Option<Timestamp>) -> SyncStatus {
    SyncStatus {
        remote,
        phase: SyncPhase::Idle,
        pending: 0,
        conflicts: 0,
        last_success,
    }
}

fn connect_folder(demo: &mut Demo, request: &Request, now: Timestamp) -> Result<Value, ApiError> {
    let call = decode_args::<ConnectFolder>(request)?;
    if call.path.trim().is_empty() {
        return Err(ApiError::Invalid("the folder path is empty".to_owned()));
    }
    demo.sync = idle(RemoteKind::Folder, Some(now));
    encode_reply::<ConnectFolder>(&demo.sync)
}

fn dropbox_begin(request: &Request) -> Result<Value, ApiError> {
    let call = decode_args::<DropboxBegin>(request)?;
    let key = call.app_key.trim();
    if key.is_empty() || !key.chars().all(|c| c.is_ascii_alphanumeric()) {
        return Err(ApiError::Invalid("the app key looks wrong".to_owned()));
    }
    let authorize_url = format!(
        "https://www.dropbox.com/oauth2/authorize?client_id={key}&response_type=code&token_access_type=offline"
    );
    encode_reply::<DropboxBegin>(&DropboxStart { authorize_url })
}

fn dropbox_finish(demo: &mut Demo, request: &Request, now: Timestamp) -> Result<Value, ApiError> {
    let call = decode_args::<DropboxFinish>(request)?;
    if call.code.trim().is_empty() {
        return Err(ApiError::Invalid("the code is empty".to_owned()));
    }
    demo.sync = idle(RemoteKind::Dropbox, Some(now));
    encode_reply::<DropboxFinish>(&demo.sync)
}
