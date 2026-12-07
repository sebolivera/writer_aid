//! Front matter lines whose values are JSON, which YAML reads the same way.

use serde::Serialize;

use crate::time::Timestamp;

/// Appends `key: value`.
pub(super) fn scalar(out: &mut String, key: &str, value: &str) {
    out.extend([key, ": ", value, "\n"]);
}

/// Appends `key:` and one `  - item` line per item; nothing when `items` is empty.
pub(super) fn list(out: &mut String, key: &str, items: &[String]) {
    if !items.is_empty() {
        out.extend([key, ":\n"]);
        for item in items {
            out.extend(["  - ", item.as_str(), "\n"]);
        }
    }
}

/// Appends `key: "<ISO time>"`, or the millisecond count for years outside 0–9999.
pub(super) fn time(out: &mut String, key: &str, at: Timestamp) {
    let value = at
        .to_iso()
        .map_or_else(|| at.millis().to_string(), |text| quote(&text));
    scalar(out, key, &value);
}

/// Appends `key: {json}` on one line; nothing if it cannot be written.
pub(super) fn json(out: &mut String, key: &str, value: &impl Serialize) {
    if let Ok(text) = serde_json::to_string(value) {
        let mut safe = String::with_capacity(text.len());
        for c in text.chars() {
            if needs_escape(c) {
                escape(&mut safe, c);
            } else {
                safe.push(c);
            }
        }
        scalar(out, key, &safe);
    }
}

/// `items` as quoted scalars.
pub(super) fn quote_all(items: &[String]) -> Vec<String> {
    items.iter().map(|item| quote(item)).collect()
}

/// `text` as a double-quoted scalar using only escapes valid in both JSON and YAML.
pub(super) fn quote(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    out.push('"');
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            other if needs_escape(other) => escape(&mut out, other),
            other => out.push(other),
        }
    }
    out.push('"');
    out
}

/// Characters YAML may read as a line break or refuse inside a line.
const fn needs_escape(c: char) -> bool {
    c.is_control()
        || matches!(
            c,
            '\u{2028}' | '\u{2029}' | '\u{FEFF}' | '\u{FFFE}' | '\u{FFFF}'
        )
}

/// Writes `c` (a character of the basic plane) as `\\uXXXX`.
fn escape(out: &mut String, c: char) {
    out.push_str("\\u");
    let code = u32::from(c);
    for shift in [12, 8, 4, 0] {
        out.extend(
            char::from_digit((code >> shift) & 0xF, 16).map(|digit| digit.to_ascii_uppercase()),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::{json, quote};

    #[test]
    fn quoting_is_json_and_yaml_safe() {
        let text = "Say \"hi\"\\\n\t\u{7F}\u{85}\u{2028}é";
        let quoted = quote(text);
        let want = format!(r#""Say \"hi\"\\\n\t\u007F\u0085{}u2028é""#, '\\');
        assert_eq!(quoted, want, "escapes");
        assert!(
            !quoted.contains(char::from_u32(0x2028).unwrap()),
            "no raw separator"
        );
        assert_eq!(
            serde_json::from_str::<String>(&quoted).unwrap(),
            text,
            "valid JSON string"
        );
    }

    #[test]
    fn json_values_stay_on_one_safe_line() {
        let mut out = String::new();
        json(&mut out, "k", &vec!["a\u{2028}b\u{85}\n"]);
        assert_eq!(out, "k: [\"a\\u2028b\\u0085\\n\"]\n", "escaped");
        let (_, value) = out.trim_end().split_once(": ").unwrap();
        let back: Vec<String> = serde_json::from_str(value).unwrap();
        assert_eq!(back, ["a\u{2028}b\u{85}\n"], "still JSON");
    }
}
