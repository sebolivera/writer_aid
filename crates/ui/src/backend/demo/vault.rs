//! Demo answers to the vault lifecycle calls: create, unlock, recover, lock, forget, status.

use serde_json::Value;
use wa_api::{
    ApiError, Call, CheckForget, CreateVault, CreatedVault, FORGET_WORD, ForgetCheck, ForgetVault,
    GetSession, LockVault, RecoverVault, Request, SessionState, SessionStatus, UnlockVault,
    decode_args, encode_reply,
};

use super::Demo;

/// The recovery words the demo "creates". Synthetic: they open nothing.
pub(super) const WORDS: [&str; 24] = [
    "anchor", "basket", "candle", "drift", "ember", "fabric", "garden", "harbor", "island",
    "jacket", "kitten", "ladder", "meadow", "needle", "orbit", "pepper", "quiet", "river",
    "saddle", "timber", "uncle", "velvet", "willow", "zebra",
];

/// Answers `request` if it is a vault call; `None` otherwise.
pub fn answer(demo: &mut Demo, request: &Request) -> Option<Result<Value, ApiError>> {
    let reply = match request.name.as_str() {
        GetSession::NAME => encode_reply::<GetSession>(&status(demo)),
        CreateVault::NAME => create(demo, request),
        UnlockVault::NAME => unlock(demo, request),
        RecoverVault::NAME => recover(demo, request),
        LockVault::NAME => {
            if demo.session == SessionState::Unlocked {
                demo.session = SessionState::Locked;
            }
            encode_reply::<LockVault>(&())
        },
        CheckForget::NAME => encode_reply::<CheckForget>(&ForgetCheck {
            remote: demo.sync.remote,
            unsynced: if unsynced_preview() {
                3
            } else {
                demo.sync.pending
            },
        }),
        ForgetVault::NAME => forget(demo, request),
        _ => return None,
    };
    Some(reply)
}

fn forget(demo: &mut Demo, request: &Request) -> Result<Value, ApiError> {
    let call = decode_args::<ForgetVault>(request)?;
    if !call.confirm.trim().eq_ignore_ascii_case(FORGET_WORD) {
        return Err(ApiError::Invalid(
            "type the word forget to confirm".to_owned(),
        ));
    }
    demo.session = SessionState::NoVault;
    demo.sync = super::device::idle(wa_api::RemoteKind::None, None);
    demo.settings = wa_api::Settings::default();
    encode_reply::<ForgetVault>(&status(demo))
}

/// `?forget=unsynced`: the demo pretends three changes wait to sync.
fn unsynced_preview() -> bool {
    let search = crate::start::search();
    crate::start::pairs(&search).any(|pair| pair == ("forget", "unsynced"))
}

/// `?rekeyed`: another device re-keyed the vault two hours ago.
fn rekeyed_preview() -> Option<wa_domain::Timestamp> {
    let search = crate::start::search();
    let asked = crate::start::pairs(&search).any(|(key, _)| key == "rekeyed");
    asked.then(|| {
        let now = crate::clock::now();
        wa_domain::Timestamp::from_millis(now.millis().saturating_sub(2 * 3_600_000))
    })
}

fn status(demo: &Demo) -> SessionStatus {
    let has_remote = demo.sync.remote != wa_api::RemoteKind::None;
    SessionStatus {
        state: demo.session,
        synthetic: true,
        device_name: "Browser demo".to_owned(),
        sync: has_remote.then(|| demo.sync.clone()),
        lock_asked_by: None,
        rekeyed: rekeyed_preview(),
    }
}

fn create(demo: &mut Demo, request: &Request) -> Result<Value, ApiError> {
    let call = decode_args::<CreateVault>(request)?;
    if demo.session != SessionState::NoVault {
        return Err(ApiError::Invalid("a vault already exists".to_owned()));
    }
    if demo.sync.remote != wa_api::RemoteKind::None {
        return Err(ApiError::Invalid(
            "this device is joining a vault. Finish joining, or disconnect first".to_owned(),
        ));
    }
    if call.passphrase.trim().is_empty() {
        return Err(ApiError::Invalid("the passphrase is empty".to_owned()));
    }
    demo.session = SessionState::Unlocked;
    let recovery_phrase = WORDS.iter().map(|word| (*word).to_owned()).collect();
    encode_reply::<CreateVault>(&CreatedVault { recovery_phrase })
}

fn unlock(demo: &mut Demo, request: &Request) -> Result<Value, ApiError> {
    let call = decode_args::<UnlockVault>(request)?;
    if demo.session == SessionState::NoVault {
        return Err(ApiError::NoVault);
    }
    if call.passphrase.is_empty() {
        return Err(ApiError::BadSecret);
    }
    demo.session = SessionState::Unlocked;
    encode_reply::<UnlockVault>(&())
}

fn recover(demo: &mut Demo, request: &Request) -> Result<Value, ApiError> {
    let call = decode_args::<RecoverVault>(request)?;
    let complete = call.phrase.len() == WORDS.len() && call.phrase.iter().all(|w| !w.is_empty());
    if !complete || call.new_passphrase.is_empty() {
        return Err(ApiError::BadSecret);
    }
    demo.session = SessionState::Unlocked;
    encode_reply::<RecoverVault>(&())
}
