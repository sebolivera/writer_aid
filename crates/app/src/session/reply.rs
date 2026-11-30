//! Typed answers to one request, and wiping requests that carry secrets.

use serde_json::Value;
use wa_api::{ApiError, Call, Request, decode_args, encode_reply};
use zeroize::Zeroize as _;

use crate::error::AppError;

/// Decodes the arguments as `C`, runs `handler`, encodes its reply.
pub(super) fn reply<C: Call>(
    request: &Request,
    handler: impl FnOnce(C) -> Result<C::Reply, AppError>,
) -> Result<Value, ApiError> {
    let call = decode_args::<C>(request)?;
    encode_reply::<C>(&handler(call)?)
}

/// Like [`reply`] for a call carrying a passphrase or recovery words: the request is
/// wiped and dropped before `handler` runs, and a decoding error never quotes it.
pub(super) fn secret<C: Call>(
    mut request: Request,
    handler: impl FnOnce(C) -> Result<C::Reply, AppError>,
) -> Result<Value, ApiError> {
    let decoded = C::deserialize(&request.args);
    wipe(&mut request.args);
    drop(request);
    let call = decoded.map_err(|_err| ApiError::Invalid("malformed arguments".to_owned()))?;
    encode_reply::<C>(&handler(call)?)
}

/// Overwrites every string in `value` with zeros.
fn wipe(value: &mut Value) {
    match value {
        Value::String(text) => text.zeroize(),
        Value::Array(items) => items.iter_mut().for_each(wipe),
        Value::Object(map) => map.values_mut().for_each(wipe),
        Value::Null | Value::Bool(_) | Value::Number(_) => {},
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::wipe;

    #[test]
    fn wipe_clears_nested_strings() {
        let mut value = json!({"phrase": ["one", "two"], "new_passphrase": "secret", "n": 1});
        wipe(&mut value);
        assert_eq!(
            value,
            json!({"phrase": ["", ""], "new_passphrase": "", "n": 1}),
            "wiped"
        );
    }
}
