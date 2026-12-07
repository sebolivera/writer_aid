//! The App key of Writer Aid's shared Dropbox app, if this build has one.
//!
//! It comes from the environment variable `WA_DROPBOX_APP_KEY` when the app is built.
//! Without it, every writer uses their own app. The key is public by design: sign-in uses
//! PKCE and no secret.

use wa_api::is_app_key;

use crate::backend;

/// The key this build was given; empty counts as none (an unset CI variable is empty).
const BUILT_WITH: Option<&str> = option_env!("WA_DROPBOX_APP_KEY");

const _: () = assert!(
    match BUILT_WITH {
        Some(key) => key.is_empty() || is_app_key(key),
        None => true,
    },
    "WA_DROPBOX_APP_KEY must be a Dropbox App key: only letters and digits"
);

/// The shared app's key, if this build has one (or the demo previews one).
pub fn built_in() -> Option<&'static str> {
    backend::preview_app_key().or_else(|| BUILT_WITH.filter(|key| !key.is_empty()))
}

/// Whether a connection made with `stored` must keep its own key when it links again: it
/// was made with another app than the shared one.
pub fn is_own(stored: &str, built_in: Option<&str>) -> bool {
    built_in != Some(stored)
}

#[cfg(test)]
mod tests {
    use super::is_own;

    #[test]
    fn only_the_shared_key_counts_as_the_shared_app() {
        assert!(!is_own("shared1", Some("shared1")), "the shared app");
        assert!(is_own("mine1", Some("shared1")), "another app");
        assert!(is_own("mine1", None), "no shared app in this build");
    }
}
