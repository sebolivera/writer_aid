//! How a refusal from Dropbox is reported.

use super::fake::{APP_KEY, Fake};
use super::{DropboxRemote, RefreshToken};
use crate::{Remote as _, RemoteEntry, Versioned};

#[test]
fn a_plain_text_refusal_is_kept_short_and_harmless() {
    let body = "Error in call to API function \"files/download\": <b>bad</b>\n".repeat(9);
    let said = super::api::said(body.as_bytes());
    assert!(
        said.starts_with("Error in call to API function \"files/download\": "),
        "{said}"
    );
    assert!(!said.contains(['<', '\n']), "{said}");
    assert_eq!(said.chars().count(), 160, "kept short");
}

const OTHER_HEADER: &str = "/v3/vault.json";

/// Whether a place holding `stored` notices another format when Dropbox answers the
/// metadata of `v3/vault.json` with the error `refusal` (none: it is simply looked at).
fn other_format_noticed(stored: &str, refusal: Option<&str>) -> bool {
    let fake = Fake::new();
    fake.server()
        .files
        .insert(stored.to_owned(), (b"x".to_vec(), "r0".to_owned()));
    if let Some(summary) = refusal {
        fake.server()
            .refusals
            .insert(OTHER_HEADER.to_owned(), summary.to_owned());
    }
    let refresh = RefreshToken::new("refresh-0".to_owned());
    let mut dropbox = DropboxRemote::new(fake.clone(), APP_KEY, refresh);
    let listed = dropbox.list().unwrap();
    assert_eq!(
        fake.server().probes,
        [OTHER_HEADER],
        "the header was looked for"
    );
    let header = RemoteEntry::unreadable("v3/vault.json".to_owned());
    assert_eq!(
        listed.contains(&header),
        !listed.is_empty(),
        "only ever unreadable"
    );
    let mut ours = Versioned::new(&mut dropbox);
    assert_eq!(ours.list().unwrap(), [], "nothing of ours");
    ours.others()
}

#[test]
fn a_header_dropbox_will_not_describe_counts_as_there_never_as_absent() {
    for summary in [
        "path/restricted_content/..",
        "path/malformed_path/..",
        "path/unsupported_content_type/",
        "other/..",
        "",
    ] {
        assert!(
            other_format_noticed(OTHER_HEADER, Some(summary)),
            "{summary:?}: may hide a newer format"
        );
    }
}

#[test]
fn only_a_genuine_not_found_means_no_other_format() {
    let not_found = Some("path/not_found/..");
    assert!(!other_format_noticed("/v3/pages/x.wa", None), "no header");
    assert!(
        !other_format_noticed(OTHER_HEADER, not_found),
        "said absent"
    );
    assert!(other_format_noticed(OTHER_HEADER, None), "a header");
}
