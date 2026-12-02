//! `OAuth2` PKCE sign-in for a public client: no secret, and Dropbox shows a code to paste.

use serde::Deserialize;
use sha2::{Digest as _, Sha256};
use zeroize::Zeroize as _;

use super::api::{TOKEN, status_error};
use super::secret::{AccessToken, RefreshToken, Secret, Tokens};
use crate::encode::{base64url, form_encode, push_form};
use crate::error::SyncError;
use crate::http::Http;

const AUTHORIZE: &str = "https://www.dropbox.com/oauth2/authorize";
const VERIFIER_LEN: usize = 64;
const UNRESERVED: &[u8; 66] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-._~";
/// Random bytes below this map evenly onto [`UNRESERVED`]; the rest are drawn again.
const ACCEPT_BELOW: u8 = 198;

/// A PKCE verifier and its S256 challenge, kept from [`authorize_url`] to [`exchange_code`].
#[derive(Debug)]
pub struct Pkce {
    verifier: Secret,
    challenge: String,
}

impl Pkce {
    /// Draws a fresh 64-character verifier from the system random source.
    ///
    /// # Errors
    /// [`SyncError::Random`] when the system has no randomness.
    pub fn new() -> Result<Self, SyncError> {
        let mut verifier = String::with_capacity(VERIFIER_LEN);
        let mut pool = [0_u8; 96];
        while verifier.len() < VERIFIER_LEN {
            getrandom::fill(&mut pool).map_err(SyncError::Random)?;
            let fresh = pool
                .iter()
                .filter(|&&byte| byte < ACCEPT_BELOW)
                .map(|&byte| unreserved(byte));
            verifier.extend(fresh.take(VERIFIER_LEN - verifier.len()));
        }
        pool.zeroize();
        Ok(Self::from_verifier(Secret::new(verifier)))
    }

    fn from_verifier(verifier: Secret) -> Self {
        let challenge = base64url(&Sha256::digest(verifier.expose().as_bytes()));
        Self {
            verifier,
            challenge,
        }
    }

    /// A PKCE pair with a known verifier, for tests.
    #[cfg(test)]
    pub(super) fn with_verifier(verifier: &str) -> Self {
        Self::from_verifier(Secret::new(verifier.to_owned()))
    }

    /// The S256 code challenge for the authorize page.
    pub const fn challenge(&self) -> &str {
        self.challenge.as_str()
    }
}

fn unreserved(byte: u8) -> char {
    UNRESERVED
        .get(usize::from(byte % 66))
        .map_or('~', |&symbol| char::from(symbol))
}

/// The page where the user allows access; Dropbox then shows a code to paste back.
pub fn authorize_url(app_key: &str, pkce: &Pkce) -> String {
    format!(
        "{AUTHORIZE}?client_id={}&response_type=code&code_challenge={}\
         &code_challenge_method=S256&token_access_type=offline",
        form_encode(app_key),
        pkce.challenge,
    )
}

/// Trades the pasted code for tokens.
///
/// # Errors
/// `Auth` when Dropbox rejects the code, `Offline` when it cannot be reached.
pub fn exchange_code(
    http: &mut dyn Http,
    app_key: &str,
    code: &str,
    pkce: &Pkce,
) -> Result<Tokens, SyncError> {
    let fields = [
        ("grant_type", "authorization_code"),
        ("code", code.trim()),
        ("client_id", app_key),
        ("code_verifier", pkce.verifier.expose()),
    ];
    let reply = token_call(http, &form(&fields))?;
    let refresh = reply
        .refresh_token
        .ok_or_else(|| SyncError::Protocol("token reply without refresh token".to_owned()))?;
    Ok(Tokens {
        access: AccessToken::new(reply.access_token),
        refresh: RefreshToken::new(refresh),
        account: reply.account_id.filter(|id| !id.is_empty()),
    })
}

/// Gets a fresh access token with the long-lived refresh token.
///
/// # Errors
/// `Auth` when the refresh token was revoked, `Offline` when Dropbox cannot be reached.
pub fn refresh(
    http: &mut dyn Http,
    app_key: &str,
    refresh_token: &RefreshToken,
) -> Result<AccessToken, SyncError> {
    let fields = [
        ("grant_type", "refresh_token"),
        ("refresh_token", refresh_token.secret()),
        ("client_id", app_key),
    ];
    Ok(AccessToken::new(
        token_call(http, &form(&fields))?.access_token,
    ))
}

/// A form body inside a [`Secret`], large enough to never reallocate.
fn form(fields: &[(&str, &str)]) -> Secret {
    let mut body = String::with_capacity(4096);
    for (index, (name, value)) in fields.iter().enumerate() {
        if index > 0 {
            body.push('&');
        }
        body.push_str(name);
        body.push('=');
        push_form(&mut body, value);
    }
    Secret::new(body)
}

#[derive(Deserialize)]
struct TokenReply {
    access_token: String,
    #[serde(default)]
    refresh_token: Option<String>,
    #[serde(default)]
    account_id: Option<String>,
}

/// Posts a form to the token endpoint and wipes the reply once parsed.
fn token_call(http: &mut dyn Http, form: &Secret) -> Result<TokenReply, SyncError> {
    let content_type = [("Content-Type", "application/x-www-form-urlencoded")];
    let mut response = http.post(TOKEN, &content_type, form.expose().as_bytes())?;
    let reply = match response.status {
        200 => serde_json::from_slice(&response.body)
            .map_err(|err| SyncError::Protocol(format!("token reply: {:?} error", err.classify()))),
        400 | 401 | 403 => Err(SyncError::Auth),
        status => Err(status_error(status)),
    };
    response.body.zeroize();
    reply
}

#[cfg(test)]
mod tests {
    use super::{Pkce, authorize_url, exchange_code, refresh};
    use crate::SyncError;
    use crate::dropbox::RefreshToken;
    use crate::dropbox::fake::{APP_KEY, CODE, Fake};

    #[test]
    fn verifiers_are_long_random_and_unreserved() {
        let first = Pkce::new().unwrap();
        let second = Pkce::new().unwrap();
        let verifier = first.verifier.expose();
        assert_eq!(verifier.len(), 64, "length");
        assert!(
            verifier
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"-._~".contains(&b)),
            "set"
        );
        assert_ne!(verifier, second.verifier.expose(), "fresh each time");
        assert_eq!(first.challenge().len(), 43, "SHA-256 in base64url");
    }

    #[test]
    fn challenge_matches_rfc_7636() {
        let pkce = Pkce::with_verifier("dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk");
        assert_eq!(
            pkce.challenge(),
            "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM",
            "appendix B"
        );
        let url = authorize_url("my key", &pkce);
        let expected = "https://www.dropbox.com/oauth2/authorize?client_id=my%20key\
            &response_type=code&code_challenge=E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM\
            &code_challenge_method=S256&token_access_type=offline";
        assert_eq!(url, expected, "no redirect: Dropbox shows the code");
    }

    #[test]
    fn exchanges_the_code_and_refreshes() {
        let mut fake = Fake::new();
        let pkce = Pkce::new().unwrap();
        fake.server().challenge = pkce.challenge().to_owned();
        let tokens = exchange_code(&mut fake, APP_KEY, &format!(" {CODE}\n"), &pkce).unwrap();
        assert_eq!(tokens.access.secret(), "access-1", "access token");
        assert_eq!(tokens.refresh.secret(), "refresh-0", "refresh token");
        assert_eq!(tokens.account.as_deref(), Some("dbid:test"), "account");
        let access = refresh(&mut fake, APP_KEY, &tokens.refresh).unwrap();
        assert_eq!(access.secret(), "access-2", "refreshed");
    }

    #[test]
    fn rejected_grants_are_auth_errors_without_details() {
        let mut fake = Fake::new();
        let wrong = Pkce::new().unwrap();
        fake.server().challenge = Pkce::new().unwrap().challenge().to_owned();
        let refused = exchange_code(&mut fake, APP_KEY, CODE, &wrong).unwrap_err();
        assert!(matches!(refused, SyncError::Auth), "wrong verifier");
        let revoked = RefreshToken::new("revoked".to_owned());
        let expired = refresh(&mut fake, APP_KEY, &revoked).unwrap_err();
        assert!(matches!(expired, SyncError::Auth), "revoked token");
        assert!(
            !expired.to_string().contains("detail"),
            "no server text in errors"
        );
        fake.server().statuses.push_back(503);
        let busy = refresh(&mut fake, APP_KEY, &revoked).unwrap_err();
        assert!(
            matches!(busy, SyncError::Offline(_)),
            "server trouble is offline"
        );
    }
}
