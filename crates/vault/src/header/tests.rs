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
        "\"format\": 2",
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
    let newer = Header::parse(b"{\"format\": 4, \"anything\": []}");
    let v2 = Header::parse_in(b"{\"format\": 3, \"anything\": []}", crate::Format::V2);
    assert!(
        matches!(v2, Err(VaultError::NewerFormat)),
        "format 3 is not format 2"
    );
    let v3 = Header::parse_in(b"{\"format\": 3, \"anything\": []}", crate::Format::V3);
    assert!(
        matches!(v3, Err(VaultError::BadHeader)),
        "format 3 where it belongs"
    );
    assert!(matches!(newer, Err(VaultError::NewerFormat)), "newer");
    let old = Header::parse(b"{\"format\": 1, \"anything\": []}");
    assert!(matches!(old, Err(VaultError::OldFormat)), "older");
    assert!(is_bad(b"not json"), "garbage");
    assert!(is_bad(b"{}"), "no format");
    assert!(is_bad(b"{\"format\": 2}"), "format only");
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
        ("\"format\": 2,", "\"format\": 2, \"extra\": true,"),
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
fn the_profile_is_bound_to_the_vault_key() {
    let (header, master) = sample();
    let text = String::from_utf8(header.to_json().unwrap()).unwrap();
    let flipped = Header::parse(text.replace("synthetic", "real").as_bytes()).unwrap();
    assert!(!flipped.accepts(&master).unwrap(), "not even the words fit");
    let pass = flipped.unlock(&SecretString::from("pass"));
    assert!(matches!(pass, Err(VaultError::BadSecret)), "nor passphrase");
}
