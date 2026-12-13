//! Demo answer to `share.take`. `?shared` pretends two shared texts wait in memory while the
//! vault is locked; nothing is ever filed, as a browser has no share sheet.

use serde_json::Value;
use wa_api::{ApiError, Call as _, Request, SessionState, SharedReport, TakeShared, encode_reply};

use super::Demo;

/// Answers `request` if it is `share.take`; `None` otherwise.
pub fn answer(demo: &Demo, request: &Request) -> Option<Result<Value, ApiError>> {
    if request.name != TakeShared::NAME {
        return None;
    }
    let asked = crate::start::pairs(&crate::start::search()).any(|(key, _value)| key == "shared");
    let held = if asked && demo.session == SessionState::Locked {
        2
    } else {
        0
    };
    Some(encode_reply::<TakeShared>(&SharedReport {
        held,
        ..SharedReport::default()
    }))
}
