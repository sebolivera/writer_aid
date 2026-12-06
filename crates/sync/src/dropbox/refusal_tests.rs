//! How a refusal from Dropbox is reported.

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
