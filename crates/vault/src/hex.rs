//! Lowercase hexadecimal for the fixed-size byte fields of `vault.json`.

use serde::de::Error as _;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// Fixed-size bytes that serialize as a lowercase hex string.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Hex<const N: usize>(pub(crate) [u8; N]);

/// Writes bytes as lowercase hex.
pub(crate) fn encode(bytes: &[u8]) -> String {
    let mut text = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        text.push(digit(byte >> 4));
        text.push(digit(byte & 0x0F));
    }
    text
}

/// Reads exactly `N` bytes of lowercase hex.
pub(crate) fn decode<const N: usize>(text: &str) -> Option<[u8; N]> {
    if text.len() != N * 2 {
        return None;
    }
    let mut out = [0_u8; N];
    let (pairs, _) = text.as_bytes().as_chunks::<2>();
    for (slot, &[high, low]) in out.iter_mut().zip(pairs) {
        *slot = (value(high)? << 4) | value(low)?;
    }
    Some(out)
}

fn digit(nibble: u8) -> char {
    char::from(if nibble < 10 {
        b'0' + nibble
    } else {
        b'a' + nibble - 10
    })
}

const fn value(digit: u8) -> Option<u8> {
    match digit {
        b'0'..=b'9' => Some(digit - b'0'),
        b'a'..=b'f' => Some(digit - b'a' + 10),
        _ => None,
    }
}

impl<const N: usize> Serialize for Hex<N> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&encode(&self.0))
    }
}

impl<'de, const N: usize> Deserialize<'de> for Hex<N> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        decode(&text)
            .map(Self)
            .ok_or_else(|| D::Error::custom("expected lowercase hex bytes"))
    }
}

#[cfg(test)]
mod tests {
    use super::{Hex, decode, encode};

    #[test]
    fn round_trips() {
        let bytes = [0x00, 0x01, 0x7F, 0x80, 0xAB, 0xFF];
        assert_eq!(
            encode(&bytes),
            "00017f80abff",
            "lowercase, two digits per byte"
        );
        assert_eq!(
            decode::<6>("00017f80abff"),
            Some(bytes),
            "decode inverts encode"
        );
    }

    #[test]
    fn rejects_bad_text() {
        assert_eq!(decode::<2>("abc"), None, "odd length");
        assert_eq!(decode::<2>("abcdef"), None, "wrong length");
        assert_eq!(decode::<2>("ABCD"), None, "uppercase is not canonical");
        assert_eq!(decode::<2>("zz00"), None, "not hex");
    }

    #[test]
    fn serde_uses_strings() {
        let json = serde_json::to_string(&Hex([0xDE, 0xAD])).unwrap();
        assert_eq!(json, "\"dead\"", "hex string in JSON");
        let back: Hex<2> = serde_json::from_str(&json).unwrap();
        assert_eq!(back, Hex([0xDE, 0xAD]), "round trip through JSON");
        let wrong = serde_json::from_str::<Hex<3>>(&json).unwrap_err();
        assert!(wrong.is_data(), "length is enforced");
    }
}
