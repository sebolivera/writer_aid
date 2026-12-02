//! Dots, and how a stamp is stored, checked and hashed.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use super::KEY;
use crate::encode::content_hash;
use crate::error::SyncError;

/// Most dots read; a longer stamp is malformed.
const MAX_READ: usize = 1000;

/// One write: a chain and the number of the write in it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Dot(String, u64);

impl Dot {
    /// The first dot of a new chain, with a random 128-bit id.
    ///
    /// # Errors
    /// [`SyncError::Random`] when the system has no randomness.
    pub fn fresh() -> Result<Self, SyncError> {
        let mut bytes = [0_u8; 16];
        getrandom::fill(&mut bytes).map_err(SyncError::Random)?;
        Ok(Self(content_hash(&bytes).chars().take(32).collect(), 1))
    }

    /// The chain's id.
    pub(super) const fn chain(&self) -> &str {
        self.0.as_str()
    }

    /// The next dot of this chain; `None` after the last number.
    pub(super) fn next(&self) -> Option<Self> {
        let number = self.1.checked_add(1)?;
        Some(Self(self.0.clone(), number))
    }

    /// Whether this is `other` or a later write of its chain.
    pub(super) fn reaches(&self, other: &Self) -> bool {
        self.0 == other.0 && self.1 >= other.1
    }
}

/// A stamp as stored: the hash of the record's content, then the dots, its own last, and
/// keys this version does not know, which every rewrite keeps (ADR 0014).
#[derive(Serialize, Deserialize)]
pub(super) struct Stamp {
    of: String,
    dots: Vec<Dot>,
    #[serde(flatten)]
    extra: Map<String, Value>,
}

impl Stamp {
    /// The dots of a sound stamp made for exactly this `content`.
    pub(super) fn read(record: &Value, content: &str) -> Option<Vec<Dot>> {
        let stamp = Self::deserialize(record.get(KEY)?).ok()?;
        let chains: BTreeSet<&str> = stamp.dots.iter().map(Dot::chain).collect();
        let sound = stamp.of == content
            && !stamp.dots.is_empty()
            && stamp.dots.len() <= MAX_READ
            && chains.len() == stamp.dots.len()
            && stamp.dots.iter().all(|dot| dot.1 > 0);
        sound.then_some(stamp.dots)
    }

    /// The keys of the stamp of `record` other than `of` and `dots`, even if it is unsound.
    pub(super) fn extra(record: &Value) -> Map<String, Value> {
        let mut extra = record
            .get(KEY)
            .and_then(Value::as_object)
            .cloned()
            .unwrap_or_default();
        extra.remove("of");
        extra.remove("dots");
        extra
    }

    /// The stored form.
    pub(super) fn json(
        content: &str,
        dots: &[Dot],
        extra: &Map<String, Value>,
    ) -> Result<Value, SyncError> {
        let stamp = Self {
            of: content.to_owned(),
            dots: dots.to_vec(),
            extra: extra.clone(),
        };
        serde_json::to_value(stamp).map_err(|_err| SyncError::Protocol("lineage".to_owned()))
    }
}

/// The hash of a record without its stamp.
pub(super) fn content(record: &Value) -> String {
    let mut text = String::new();
    write(record, Some(KEY), &mut text);
    content_hash(text.as_bytes())
}

/// Writes `value` as JSON with sorted keys, so equal records always hash the same.
fn write(value: &Value, without: Option<&str>, out: &mut String) {
    match value {
        Value::Object(fields) => {
            let mut keys: Vec<&String> = fields.keys().collect();
            keys.sort();
            out.push('{');
            for key in keys.into_iter().filter(|key| Some(key.as_str()) != without) {
                out.push_str(&Value::String(key.clone()).to_string());
                out.push(':');
                write(fields.get(key).unwrap_or(&Value::Null), None, out);
                out.push(',');
            }
            out.push('}');
        },
        Value::Array(items) => {
            out.push('[');
            for item in items {
                write(item, None, out);
                out.push(',');
            }
            out.push(']');
        },
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => {
            out.push_str(&value.to_string());
        },
    }
}
