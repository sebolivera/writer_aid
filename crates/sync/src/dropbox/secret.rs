//! Secrets that are wiped from memory when dropped and never shown by `Debug`.

use std::fmt;

use zeroize::Zeroizing;

/// A string overwritten with zeros when dropped.
pub(crate) struct Secret(Zeroizing<String>);

impl Secret {
    /// Takes ownership of `text`.
    pub(crate) fn new(text: String) -> Self {
        Self(Zeroizing::new(text))
    }

    /// `Bearer <token>`, built without reallocating.
    pub(crate) fn bearer(token: &str) -> Self {
        let mut text = String::with_capacity(token.len() + 7);
        text.push_str("Bearer ");
        text.push_str(token);
        Self::new(text)
    }

    /// The secret text.
    pub(crate) fn expose(&self) -> &str {
        self.0.as_str()
    }
}

impl fmt::Debug for Secret {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("<redacted>")
    }
}

/// A short-lived Dropbox access token.
#[derive(Debug)]
pub struct AccessToken(Secret);

impl AccessToken {
    /// Wraps a token string.
    pub fn new(token: String) -> Self {
        Self(Secret::new(token))
    }

    /// The token text, for an `Authorization` header.
    pub fn secret(&self) -> &str {
        self.0.expose()
    }
}

/// A long-lived Dropbox refresh token. Store it encrypted, never in plain text.
#[derive(Debug)]
pub struct RefreshToken(Secret);

impl RefreshToken {
    /// Wraps a token string, for example one loaded from encrypted settings.
    pub fn new(token: String) -> Self {
        Self(Secret::new(token))
    }

    /// The token text, to store encrypted.
    pub fn secret(&self) -> &str {
        self.0.expose()
    }
}

/// Both tokens Dropbox returns for a pasted code.
#[derive(Debug)]
pub struct Tokens {
    /// Valid for a few hours.
    pub access: AccessToken,
    /// Valid until the user revokes access.
    pub refresh: RefreshToken,
    /// The account's stable id. With the app key it names one App folder.
    pub account: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::{AccessToken, RefreshToken, Secret, Tokens};

    #[test]
    fn debug_never_shows_tokens() {
        let tokens = Tokens {
            access: AccessToken::new("sl.access-secret".to_owned()),
            refresh: RefreshToken::new("refresh-secret".to_owned()),
            account: None,
        };
        let shown = format!("{tokens:?} {:?}", Secret::bearer("bearer-secret"));
        assert!(!shown.contains("secret"), "redacted: {shown}");
        assert_eq!(tokens.access.secret(), "sl.access-secret", "access kept");
        assert_eq!(tokens.refresh.secret(), "refresh-secret", "refresh kept");
        assert_eq!(Secret::bearer("t").expose(), "Bearer t", "bearer header");
    }
}
