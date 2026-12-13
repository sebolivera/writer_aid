//! Lowercase hex, for the slot file and the Keystore plugin's arguments.

use core::fmt::Write as _;

use wa_vault::Zeroizing;

use crate::error::AppError;

/// `bytes` as lowercase hex.
pub(crate) fn encode(bytes: &[u8]) -> String {
    let mut text = String::with_capacity(bytes.len().saturating_mul(2));
    for byte in bytes {
        let _infallible: core::fmt::Result = write!(text, "{byte:02x}");
    }
    text
}

/// Hex back to bytes, wiped when dropped; [`AppError::Malformed`] for anything else.
pub(crate) fn decode(text: &str) -> Result<Zeroizing<Vec<u8>>, AppError> {
    let digits = text.as_bytes();
    if !digits.len().is_multiple_of(2) || !digits.iter().all(u8::is_ascii_hexdigit) {
        return Err(AppError::Malformed);
    }
    let mut bytes = Zeroizing::new(Vec::with_capacity(digits.len() / 2));
    for pair in digits.as_chunks::<2>().0 {
        let pair = core::str::from_utf8(pair).map_err(|_err| AppError::Malformed)?;
        bytes.push(u8::from_str_radix(pair, 16).map_err(|_err| AppError::Malformed)?);
    }
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use super::{decode, encode};

    #[test]
    fn round_trips_and_refuses_junk() {
        let bytes = [0_u8, 1, 0xAB, 0xFF];
        assert_eq!(encode(&bytes), "0001abff");
        assert_eq!(
            decode("0001ABff").unwrap().as_slice(),
            &bytes,
            "either case"
        );
        assert!(decode("abc").is_err(), "odd length");
        assert!(decode("zz").is_err(), "not hex");
        assert!(decode("+1").is_err(), "no signs");
    }
}
