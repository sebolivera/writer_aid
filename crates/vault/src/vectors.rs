//! Fixed test vectors; the same values are listed in `docs/architecture/vault-format.md`.

use secrecy::SecretString;
use sha2::{Digest as _, Sha256};
use wa_domain::VaultId;

use crate::envelope::{self, Address, ObjectKind};
use crate::error::VaultError;
use crate::header::{Header, Profile};
use crate::hex;
use crate::kdf::KdfParams;
use crate::keys::MasterKey;
use crate::keyslot::{self, Keyslot};
use crate::recovery::RecoveryPhrase;

const VAULT: [u8; 16] = [0xAA; 16];
const PASSPHRASE: &str = "correct horse battery staple";

const OBJECTS_KEY: &str = "55b44e332f18ea01a1671c627f354c118dd4233f5542963efdbc54daf2aa6233";
const KEY_CHECK: &str = "97d1e23d9825923931359519604174e7";
const KEK: &str = "815e1dac74263b3a086d0000d620265888a2df906204a2ba9bb53a522813adff";
const WRAPPED_KEY: &str = "973c3cb1f852276cc19a02bbd4fc35c0542a810c2935c5a7d3019fb91d689423590dee13445f39bca0df334350e1a86a";
const ENVELOPE_HEADER: &str = "5741563101aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaabbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb333333333333333333333333333333333333333333333333";
const ENVELOPE_TAG: &str = "c823b9234ac46a896fa5a7a82b8915a0";
const ENVELOPE_SHA256: &str = "3bee6795e125acbf491d9b1802c3a87cbaf36d30e7443cb7e2c51ba220729786";
const PHRASE: &str = "abandon amount liar amount expire adjust cage candy arch gather drum bullet absurd math era live bid rhythm alien crouch range attend journey unaware";

fn master() -> MasterKey {
    let mut bytes = [0_u8; 32];
    for (byte, value) in bytes.iter_mut().zip(0_u8..) {
        *byte = value;
    }
    MasterKey::from_bytes(&bytes)
}

#[test]
fn subkeys_and_key_check() {
    let vault = VaultId::from_bytes(VAULT);
    let objects = master().object_key(&vault).unwrap();
    assert_eq!(
        hex::encode(objects.as_bytes()),
        OBJECTS_KEY,
        "objects subkey"
    );
    assert_eq!(
        hex::encode(&master().key_check(&vault).unwrap()),
        KEY_CHECK,
        "key_check"
    );
}

#[test]
fn passphrase_keyslot() {
    let fast = KdfParams::fast_insecure();
    let kek = fast.derive(PASSPHRASE.as_bytes(), &[0x11; 16]).unwrap();
    assert_eq!(
        hex::encode(kek.as_slice()),
        KEK,
        "Argon2id key-encryption key"
    );
    let binding = keyslot::binding(&VaultId::from_bytes(VAULT), Profile::Synthetic);
    let pass = SecretString::from(PASSPHRASE);
    let slot = Keyslot::wrap_with(&master(), &pass, fast, &binding, ([0x11; 16], [0x22; 24]));
    let json = serde_json::to_value(slot.unwrap()).unwrap();
    assert_eq!(json["wrapped_key"], WRAPPED_KEY, "wrapped vault key");
}

#[test]
fn page_envelope() {
    let key = master().object_key(&VaultId::from_bytes(VAULT)).unwrap();
    let address = Address {
        kind: ObjectKind::Page,
        vault: VAULT,
        object: [0xBB; 16],
    };
    let sealed = envelope::seal_with_nonce(&key, &address, &[0x33; 24], b"Call me Ishmael.");
    let sealed = sealed.unwrap();
    assert_eq!(sealed.len(), 4173, "61 + 4096 + 16 bytes");
    assert_eq!(
        hex::encode(&sealed[..61]),
        ENVELOPE_HEADER,
        "header, also the AAD"
    );
    assert_eq!(
        hex::encode(&sealed[sealed.len() - 16..]),
        ENVELOPE_TAG,
        "Poly1305 tag"
    );
    assert_eq!(
        hex::encode(&Sha256::digest(&sealed)),
        ENVELOPE_SHA256,
        "whole envelope"
    );
}

#[test]
fn recovery_phrase() {
    let words = RecoveryPhrase::from_key(&master()).words();
    assert_eq!(words.as_str(), PHRASE, "24 words of the vault key");
}

/// The `vault.json` example of the format document, built from the vectors above.
const DOC_HEADER: &str = r#"{
  "format": 1,
  "vault_id": "5anananananananananananana",
  "profile": "synthetic",
  "created_ms": 1795824000000,
  "key_check": "97d1e23d9825923931359519604174e7",
  "keyslots": [
    {
      "type": "passphrase",
      "kdf": {
        "algorithm": "argon2id",
        "version": 19,
        "memory_kib": 256,
        "iterations": 1,
        "lanes": 1,
        "salt": "11111111111111111111111111111111"
      },
      "nonce": "222222222222222222222222222222222222222222222222",
      "wrapped_key": "973c3cb1f852276cc19a02bbd4fc35c0542a810c2935c5a7d3019fb91d689423590dee13445f39bca0df334350e1a86a"
    }
  ]
}
"#;

#[test]
fn documented_header_unlocks() {
    let header = Header::parse(DOC_HEADER.as_bytes()).unwrap();
    assert_eq!(
        header.vault_id(),
        VaultId::from_bytes(VAULT),
        "vault id text form"
    );
    let unlocked = header.unlock(&SecretString::from(PASSPHRASE)).unwrap();
    assert_eq!(
        unlocked.as_bytes(),
        master().as_bytes(),
        "the example unlocks"
    );
    let written = String::from_utf8(header.to_json().unwrap()).unwrap();
    assert_eq!(
        written, DOC_HEADER,
        "the example is exactly what the code writes"
    );
    let real = Header::parse(DOC_HEADER.replace("synthetic", "real").as_bytes()).unwrap();
    let flipped = real.unlock(&SecretString::from(PASSPHRASE));
    assert!(
        matches!(flipped, Err(VaultError::BadSecret)),
        "profile is authenticated"
    );
}
