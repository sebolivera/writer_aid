//! Validated lowercase keys used for kinds and sheet fields.

use core::fmt;

use serde::{Deserialize, Serialize};

/// Maximum length of a [`KindKey`] or [`FieldKey`].
pub const KEY_MAX_LEN: usize = 32;

/// Why a text is not a valid key.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("a key is 1-{KEY_MAX_LEN} characters of a-z, 0-9 and '-', starting with a letter or digit")]
pub struct KeyError;

fn validate(text: &str) -> Result<(), KeyError> {
    let mut bytes = text.bytes();
    let first_ok = bytes
        .next()
        .is_some_and(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit());
    let rest_ok =
        bytes.all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-');
    if first_ok && rest_ok && text.len() <= KEY_MAX_LEN {
        Ok(())
    } else {
        Err(KeyError)
    }
}

/// Stable key of a page kind, such as `scene` or `character`. Never renamed.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct KindKey(String);

/// Stable key of a sheet field, such as `role` or `home`. Never renamed.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct FieldKey(String);

impl KindKey {
    /// Wraps one of this crate's own constant keys, which tests prove valid.
    pub(crate) fn from_static(text: &'static str) -> Self {
        Self(text.to_owned())
    }

    /// Validates and wraps a key.
    ///
    /// # Errors
    /// Returns [`KeyError`] if the text is not a valid key.
    pub fn new(text: &str) -> Result<Self, KeyError> {
        validate(text).map(|()| Self(text.to_owned()))
    }

    /// The key as text.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl FieldKey {
    /// Wraps one of this crate's own constant keys, which tests prove valid.
    pub(crate) fn from_static(text: &'static str) -> Self {
        Self(text.to_owned())
    }

    /// Validates and wraps a key.
    ///
    /// # Errors
    /// Returns [`KeyError`] if the text is not a valid key.
    pub fn new(text: &str) -> Result<Self, KeyError> {
        validate(text).map(|()| Self(text.to_owned()))
    }

    /// The key as text.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<String> for KindKey {
    type Error = KeyError;

    fn try_from(text: String) -> Result<Self, Self::Error> {
        validate(&text).map(|()| Self(text))
    }
}

impl TryFrom<String> for FieldKey {
    type Error = KeyError;

    fn try_from(text: String) -> Result<Self, Self::Error> {
        validate(&text).map(|()| Self(text))
    }
}

impl From<KindKey> for String {
    fn from(key: KindKey) -> Self {
        key.0
    }
}

impl From<FieldKey> for String {
    fn from(key: FieldKey) -> Self {
        key.0
    }
}

impl fmt::Display for KindKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl fmt::Display for FieldKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

#[cfg(test)]
mod tests {
    use super::{KeyError, KindKey};

    #[test]
    fn accepts_simple_keys() {
        assert!(KindKey::new("scene").is_ok(), "plain word");
        assert!(KindKey::new("point-of-view").is_ok(), "dashes inside");
    }

    #[test]
    fn rejects_bad_keys() {
        for bad in ["", "-lead", "Upper", "with space", "é", &"x".repeat(33)] {
            assert_eq!(KindKey::new(bad), Err(KeyError), "{bad:?} must be rejected");
        }
    }
}
