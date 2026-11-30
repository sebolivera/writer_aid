use secrecy::SecretString;
use wa_domain::VaultId;

use super::{Header, Profile};
use crate::error::VaultError;
use crate::kdf::KdfParams;
use crate::keys::MasterKey;

fn sample() -> (Header, MasterKey) {
    let master = MasterKey::from_bytes(&[4; 32]);
    let header = Header::fresh(VaultId::from_bytes([5; 16]), Profile::Synthetic, &master)
        .unwrap()
        .with_passphrase(
            &master,
            &SecretString::from("pass"),
            KdfParams::fast_insecure(),
        )
        .unwrap();
    (header, master)
}

fn is_bad(bytes: &[u8]) -> bool {
    matches!(Header::parse(bytes), Err(VaultError::BadHeader))
}

#[test]
fn json_round_trips() {
    let (header, _) = sample();
    let json = header.to_json().unwrap();
    assert_eq!(
        Header::parse(&json).unwrap(),
        header,
        "parse inverts to_json"
    );
    let text = String::from_utf8(json).unwrap();
    for field in [
        "\"format\": 1",
        "\"profile\": \"synthetic\"",
        "\"type\": \"passphrase\"",
        "\"algorithm\": \"argon2id\"",
        "\"version\": 19",
    ] {
        assert!(text.contains(field), "header has {field}");
    }
}

#[test]
fn rejects_other_formats_and_garbage() {
    let newer = Header::parse(b"{\"format\": 2, \"anything\": []}");
    assert!(
        matches!(newer, Err(VaultError::UnsupportedFormat)),
        "newer format"
    );
    assert!(is_bad(b"not json"), "garbage");
    assert!(is_bad(b"{}"), "no format");
    assert!(is_bad(b"{\"format\": 1}"), "format only");
}

#[test]
fn rejects_edited_fields() {
    let (header, master) = sample();
    let text = String::from_utf8(header.to_json().unwrap()).unwrap();
    for (from, to) in [
        ("\"lanes\": 1", "\"lanes\": 0"),
        ("\"memory_kib\": 256", "\"memory_kib\": 4294967295"),
        ("\"iterations\": 1", "\"iterations\": 100000"),
        ("\"version\": 19", "\"version\": 16"),
        ("\"profile\": \"synthetic\"", "\"profile\": \"demo\""),
        ("\"type\": \"passphrase\"", "\"type\": \"keystore\""),
        ("\"format\": 1,", "\"format\": 1, \"extra\": true,"),
    ] {
        let edited = text.replace(from, to);
        assert_ne!(edited, text, "{from} is in the header");
        assert!(is_bad(edited.as_bytes()), "{from} -> {to} is refused");
    }
    let empty = Header::fresh(VaultId::from_bytes([5; 16]), Profile::Real, &master).unwrap();
    assert!(
        is_bad(&empty.to_json().unwrap()),
        "a header needs a keyslot"
    );
}

#[test]
fn unlock_checks_passphrase_and_key_check() {
    let (header, master) = sample();
    let unlocked = header.unlock(&SecretString::from("pass")).unwrap();
    assert_eq!(unlocked.as_bytes(), master.as_bytes(), "right passphrase");
    let wrong = header.unlock(&SecretString::from("Pass"));
    assert!(
        matches!(wrong, Err(VaultError::BadSecret)),
        "wrong passphrase"
    );
    assert!(header.accepts(&master).unwrap(), "key check matches");
    assert!(
        !header.accepts(&MasterKey::from_bytes(&[5; 32])).unwrap(),
        "other key fails"
    );
}

#[test]
fn real_profile_needs_the_floor() {
    let master = MasterKey::from_bytes(&[4; 32]);
    let real = Header::fresh(VaultId::from_bytes([5; 16]), Profile::Real, &master).unwrap();
    let pass = SecretString::from("pass");
    let weak = real.with_passphrase(&master, &pass, KdfParams::fast_insecure());
    assert!(
        matches!(weak, Err(VaultError::KdfSettings)),
        "fast_insecure is refused"
    );
    assert!(
        real.created().millis() > 1_700_000_000_000,
        "created is the current time"
    );
}

#[test]
fn only_cheap_synthetic_headers_look_synthetic() {
    let (header, master) = sample();
    assert!(header.looks_synthetic(), "made by a development build");
    let real = Header::fresh(VaultId::from_bytes([5; 16]), Profile::Real, &master)
        .unwrap()
        .with_passphrase(&master, &SecretString::from("pass"), KdfParams::default())
        .unwrap();
    assert!(!real.looks_synthetic(), "a real header");
    let text = String::from_utf8(real.to_json().unwrap()).unwrap();
    let flipped = text.replace("\"real\"", "\"synthetic\"");
    let tampered = Header::parse(flipped.as_bytes()).unwrap();
    assert_eq!(
        tampered.profile(),
        Profile::Synthetic,
        "profile flipped by hand"
    );
    assert!(
        !tampered.looks_synthetic(),
        "its keyslot still has real costs"
    );
}
