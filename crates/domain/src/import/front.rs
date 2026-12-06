//! Reads the front matter the export writes: `key: value` lines and `  - item` lists,
//! values as JSON. For hand edits, a bare word is taken as text, `[a, 'b']` as a list,
//! and a leading byte order mark is skipped.

use std::collections::BTreeMap;

use serde::de::DeserializeOwned;

use crate::time::Timestamp;

/// Why a file is skipped; fixed words, never the writer's text.
pub(super) type Why = &'static str;

/// One value: the raw text after `key: `, or the raw items of a list.
enum Value {
    Scalar(String),
    List(Vec<String>),
}

/// The keys of one front matter block; the first of repeated keys wins.
pub(super) struct Front {
    values: BTreeMap<String, Value>,
}

/// The front matter of `text` and the body after it; `None` without a `---` block.
pub(super) fn split(text: &str) -> Option<(Front, &str)> {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let rest = text
        .strip_prefix("---\n")
        .or_else(|| text.strip_prefix("---\r\n"))?;
    let mut values: BTreeMap<String, Value> = BTreeMap::new();
    let mut open: Option<String> = None;
    let mut at = 0;
    for line in rest.split_inclusive('\n') {
        at += line.len();
        let line = line.trim_end_matches(['\n', '\r']);
        if line == "---" {
            return Some((Front { values }, rest.get(at..).unwrap_or_default()));
        }
        if let Some(item) = line.strip_prefix("  - ") {
            if let Some(Value::List(items)) = open.as_ref().and_then(|key| values.get_mut(key)) {
                items.push(item.to_owned());
            }
            continue;
        }
        open = None;
        if let Some(key) = line.strip_suffix(':') {
            open = Some(key.to_owned());
            values
                .entry(key.to_owned())
                .or_insert(Value::List(Vec::new()));
        } else if let Some((key, value)) = line.split_once(": ") {
            values
                .entry(key.to_owned())
                .or_insert_with(|| Value::Scalar(value.to_owned()));
        }
    }
    None
}

impl Front {
    /// Whether `key` is present.
    pub(super) fn has(&self, key: &str) -> bool {
        self.values.contains_key(key)
    }

    /// The text of `key`: a JSON string, or the bare value as written.
    pub(super) fn text(&self, key: &str) -> Result<Option<String>, Why> {
        match self.values.get(key) {
            None => Ok(None),
            Some(Value::Scalar(raw)) => text_of(raw).map(Some),
            Some(Value::List(_)) => Err("a value that should be text is a list"),
        }
    }

    /// The texts of list `key`; empty when missing.
    pub(super) fn texts(&self, key: &str) -> Result<Vec<String>, Why> {
        match self.values.get(key) {
            None => Ok(Vec::new()),
            Some(Value::List(items)) => items.iter().map(|item| text_of(item)).collect(),
            Some(Value::Scalar(raw)) => flow(raw),
        }
    }

    /// `key` read as JSON into `T`.
    pub(super) fn json<T: DeserializeOwned>(&self, key: &str) -> Result<Option<T>, Why> {
        match self.values.get(key) {
            None => Ok(None),
            Some(Value::Scalar(raw)) => serde_json::from_str(raw)
                .map(Some)
                .map_err(|_err| "a value is not valid"),
            Some(Value::List(_)) => Err("a value is not valid"),
        }
    }

    /// `key` as a time: ISO 8601 UTC text or a millisecond count.
    pub(super) fn time(&self, key: &str) -> Result<Option<Timestamp>, Why> {
        let Some(Value::Scalar(raw)) = self.values.get(key) else {
            return if self.has(key) {
                Err("a time is not valid")
            } else {
                Ok(None)
            };
        };
        if let Ok(millis) = raw.trim().parse::<i64>() {
            return Ok(Some(Timestamp::from_millis(millis)));
        }
        let text = text_of(raw)?;
        Timestamp::parse_iso(&text)
            .map(Some)
            .ok_or("a time is not valid")
    }
}

/// A one-line list: JSON, or YAML's `[a, "b, c", 'd']`.
fn flow(raw: &str) -> Result<Vec<String>, Why> {
    if let Ok(items) = serde_json::from_str(raw) {
        return Ok(items);
    }
    let inner = raw
        .trim()
        .strip_prefix('[')
        .and_then(|rest| rest.strip_suffix(']'));
    let inner = inner.ok_or("a list is not valid")?;
    let mut items = Vec::new();
    let mut item = String::new();
    let mut quote: Option<char> = None;
    for c in inner.chars() {
        match (quote, c) {
            (None, ',') => items.push(core::mem::take(&mut item)),
            (None, '"' | '\'') => quote = Some(c),
            (Some(open), _) if c == open => quote = None,
            _ => item.push(c),
        }
    }
    if quote.is_some() {
        return Err("a list is not valid");
    }
    items.push(item);
    let items = items.iter().map(|word| word.trim().to_owned());
    Ok(items.filter(|word| !word.is_empty()).collect())
}

/// A JSON string, or a bare value taken as written (trimmed).
fn text_of(raw: &str) -> Result<String, Why> {
    let raw = raw.trim();
    if raw.starts_with('"') {
        serde_json::from_str(raw).map_err(|_err| "a quoted text is not valid")
    } else {
        Ok(raw.to_owned())
    }
}

#[cfg(test)]
mod tests {
    use super::split;

    #[test]
    fn reads_what_the_export_writes() {
        let text = "---\r\ntitle: \"Say \\\"hi\\\"\"\nkind: scene\ntags:\n  - \"a\"\n  - b\n\
            empty:\ncreated: \"2024-02-29T12:34Z\"\nn: 5\n---\nBody\n---\nmore";
        let (front, body) = split(text).unwrap();
        assert_eq!(body, "Body\n---\nmore", "body after the first closing line");
        assert_eq!(
            front.text("title").unwrap().unwrap(),
            "Say \"hi\"",
            "quoted"
        );
        assert_eq!(front.text("kind").unwrap().unwrap(), "scene", "bare word");
        assert_eq!(front.texts("tags").unwrap(), ["a", "b"], "list");
        assert!(front.texts("empty").unwrap().is_empty(), "empty list");
        assert_eq!(front.json::<i64>("n").unwrap(), Some(5), "number");
        let created = front.time("created").unwrap().unwrap();
        assert_eq!(created.millis(), 1_709_210_040_000, "time");
        assert!(front.text("tags").is_err(), "a list is not text");
        assert_eq!(front.text("missing").unwrap(), None, "missing");
    }

    #[test]
    fn needs_a_closed_block() {
        assert!(split("no front matter").is_none(), "no opening line");
        assert!(split("---\ntitle: x\n").is_none(), "never closed");
        let (_, body) = split("---\n---\n").unwrap();
        assert_eq!(body, "", "empty block, empty body");
    }
}
