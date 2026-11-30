//! Small encoders: content hashes, base64url, form encoding and header-safe JSON.

use sha2::{Digest as _, Sha256};

/// Lowercase hex SHA-256 of `bytes`: the engine's content hash and the folder revision.
pub(crate) fn content_hash(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(64);
    for byte in &Sha256::digest(bytes) {
        out.push(hex_lower(byte >> 4));
        out.push(hex_lower(byte & 15));
    }
    out
}

fn hex_lower(nibble: u8) -> char {
    char::from(if nibble < 10 {
        b'0' + nibble
    } else {
        b'a' + (nibble - 10)
    })
}

/// Base64url without padding (RFC 4648, section 5).
pub(crate) fn base64url(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let (first, second, third) = match *chunk {
            [x, y, z] => (x, y, z),
            [x, y] => (x, y, 0),
            [x] => (x, 0, 0),
            _ => continue,
        };
        let sextets = [
            first >> 2,
            ((first & 3) << 4) | (second >> 4),
            ((second & 15) << 2) | (third >> 6),
            third & 63,
        ];
        out.extend(
            sextets
                .iter()
                .take(chunk.len() + 1)
                .map(|&sextet| symbol(sextet)),
        );
    }
    out
}

/// The base64url character for a 6-bit value.
fn symbol(sextet: u8) -> char {
    let byte = match sextet {
        0..=25 => b'A' + sextet,
        26..=51 => b'a' + (sextet - 26),
        52..=61 => b'0' + (sextet - 52),
        62 => b'-',
        _ => b'_',
    };
    char::from(byte)
}

/// Percent-encodes `text` for a URL query, keeping only unreserved characters.
pub(crate) fn form_encode(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    push_form(&mut out, text);
    out
}

/// Appends `text` to `out` percent-encoded, keeping only unreserved characters (RFC 3986).
pub(crate) fn push_form(out: &mut String, text: &str) {
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.' | b'_' | b'~') {
            out.push(char::from(byte));
        } else {
            out.push('%');
            out.push(hex_lower(byte >> 4).to_ascii_uppercase());
            out.push(hex_lower(byte & 15).to_ascii_uppercase());
        }
    }
}

/// Makes JSON safe for an HTTP header: non-ASCII characters and DEL become `\uXXXX`.
pub(crate) fn header_json(json: &str) -> String {
    let mut out = String::with_capacity(json.len());
    for ch in json.chars() {
        if ch.is_ascii() && ch != '\u{7f}' {
            out.push(ch);
        } else {
            let mut units = [0_u16; 2];
            for unit in ch.encode_utf16(&mut units).iter() {
                out.push_str("\\u");
                for byte in unit.to_be_bytes() {
                    out.push(hex_lower(byte >> 4));
                    out.push(hex_lower(byte & 15));
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::{base64url, content_hash, form_encode, header_json};

    #[test]
    fn hashes_like_sha256() {
        let expected = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
        assert_eq!(content_hash(b"abc"), expected, "FIPS 180-2 example");
    }

    #[test]
    fn encodes_base64url_test_vectors() {
        let vectors = [
            ("", ""),
            ("f", "Zg"),
            ("ab", "YWI"),
            ("foo", "Zm9v"),
            ("foob", "Zm9vYg"),
            ("fooba", "Zm9vYmE"),
            ("foobar", "Zm9vYmFy"),
        ];
        for (plain, encoded) in vectors {
            assert_eq!(
                base64url(plain.as_bytes()),
                encoded,
                "RFC 4648 vector {plain:?}"
            );
        }
        assert_eq!(base64url(&[0xFB, 0xFF]), "-_8", "URL-safe symbols");
    }

    #[test]
    fn percent_encodes_all_but_unreserved() {
        assert_eq!(form_encode("aZ09-._~"), "aZ09-._~", "unreserved stay");
        assert_eq!(
            form_encode("a b&c=d/é"),
            "a%20b%26c%3Dd%2F%C3%A9",
            "the rest is escaped"
        );
    }

    #[test]
    fn escapes_json_for_headers() {
        let json = r#"{"path":"/pages/Zoë’s 😀\u007f"}"#.replace("\\u007f", "\u{7f}");
        let escaped = header_json(&json);
        assert!(escaped.is_ascii(), "only ASCII remains");
        let expected = r#"{"path":"/pages/Zo\u00eb\u2019s \ud83d\ude00\u007f"}"#;
        assert_eq!(escaped, expected, "escapes");
        let back: serde_json::Value = serde_json::from_str(&escaped).unwrap();
        assert_eq!(back.to_string(), json, "decodes to the same JSON");
    }
}
