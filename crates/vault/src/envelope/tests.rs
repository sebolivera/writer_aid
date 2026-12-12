use proptest::collection::vec;
use proptest::prelude::{ProptestConfig, any, proptest};
use wa_domain::VaultId;

use super::{Address, HEADER_LEN, MAX_ENVELOPE, ObjectKind, TAG_LEN, open, seal, unpad};
use crate::error::VaultError;
use crate::keys::{MasterKey, ObjectKey};
use crate::padding::{MAX_PAYLOAD, padded_len};

const PAGE: Address = Address {
    kind: ObjectKind::Page,
    vault: [1; 16],
    object: [2; 16],
};

fn key(byte: u8) -> ObjectKey {
    MasterKey::from_bytes(&[byte; 32])
        .object_key(&VaultId::from_bytes([1; 16]), crate::Profile::Synthetic)
        .unwrap()
}

fn is_damaged(result: &Result<zeroize::Zeroizing<Vec<u8>>, VaultError>) -> bool {
    matches!(result, Err(VaultError::Damaged))
}

#[test]
fn round_trips_at_padding_edges() {
    for len in [0_usize, 1, 4091, 4092, 4093, 10_000] {
        let payload: Vec<u8> = (0..len).map(|i| u8::try_from(i % 251).unwrap()).collect();
        let sealed = seal(&key(7), &PAGE, &payload).unwrap();
        let expected = HEADER_LEN + padded_len(len).unwrap() + TAG_LEN;
        assert_eq!(
            sealed.len(),
            expected,
            "header + Padmé size + tag for {len}"
        );
        let opened = open(&key(7), &PAGE, &sealed).unwrap();
        assert_eq!(opened.as_slice(), payload.as_slice(), "round trip at {len}");
    }
}

#[test]
fn every_single_bit_flip_fails() {
    let sealed = seal(&key(7), &PAGE, b"one small envelope").unwrap();
    let mut copy = sealed.clone();
    for bit in 0..sealed.len() * 8 {
        let (index, mask) = (bit / 8, 1_u8 << (bit % 8));
        copy[index] ^= mask;
        assert!(
            is_damaged(&open(&key(7), &PAGE, &copy)),
            "flipped bit {bit} is caught"
        );
        copy[index] ^= mask;
    }
    assert!(
        open(&key(7), &PAGE, &copy).is_ok_and(|plain| plain.as_slice() == b"one small envelope"),
        "restored"
    );
}

fn check_flip(payload: &[u8], bit: usize) {
    let mut sealed = seal(&key(7), &PAGE, payload).unwrap();
    let position = bit % (sealed.len() * 8);
    sealed[position / 8] ^= 1 << (position % 8);
    assert!(
        is_damaged(&open(&key(7), &PAGE, &sealed)),
        "flipped bit {position} is caught"
    );
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(256))]

    #[test]
    fn any_bit_flip_fails(payload in vec(any::<u8>(), 0..9000), bit in any::<usize>()) {
        check_flip(&payload, bit);
    }
}

#[test]
fn truncation_and_extension_fail() {
    let small = seal(&key(7), &PAGE, b"cut me").unwrap();
    for len in 0..small.len() {
        assert!(
            is_damaged(&open(&key(7), &PAGE, &small[..len])),
            "prefix of {len} bytes"
        );
    }
    let mut longer = small;
    longer.push(0);
    assert!(
        is_damaged(&open(&key(7), &PAGE, &longer)),
        "an extra byte is caught"
    );
    let big = seal(&key(7), &PAGE, &[b'x'; 5000]).unwrap();
    let cut = HEADER_LEN + 4096 + TAG_LEN;
    assert!(
        is_damaged(&open(&key(7), &PAGE, &big[..cut])),
        "a cut at a valid size fails the tag"
    );
}

#[test]
fn wrong_address_or_key_fails() {
    let sealed = seal(&key(7), &PAGE, b"misplaced").unwrap();
    for other in [
        Address {
            kind: ObjectKind::Snapshot,
            ..PAGE
        },
        Address {
            vault: [9; 16],
            ..PAGE
        },
        Address {
            object: [9; 16],
            ..PAGE
        },
    ] {
        assert!(
            is_damaged(&open(&key(7), &other, &sealed)),
            "{other:?} is refused"
        );
    }
    assert!(
        is_damaged(&open(&key(8), &PAGE, &sealed)),
        "another key is refused"
    );
}

#[test]
fn relabelled_headers_fail_authentication() {
    let mut sealed = seal(&key(7), &PAGE, b"relabel").unwrap();
    sealed[4] = 2;
    let snapshot = Address {
        kind: ObjectKind::Snapshot,
        ..PAGE
    };
    assert!(
        is_damaged(&open(&key(7), &snapshot, &sealed)),
        "AAD binds the kind"
    );
    sealed[4] = 1;
    sealed[21..37].copy_from_slice(&[3; 16]);
    let moved = Address {
        object: [3; 16],
        ..PAGE
    };
    assert!(
        is_damaged(&open(&key(7), &moved, &sealed)),
        "AAD binds the object id"
    );
}

#[test]
fn nonces_are_fresh_and_plaintext_hidden() {
    let marker = b"MARKER-in-the-payload";
    let first = seal(&key(7), &PAGE, marker).unwrap();
    let second = seal(&key(7), &PAGE, marker).unwrap();
    assert_ne!(first, second, "a random nonce per seal");
    assert!(
        !first.windows(marker.len()).any(|window| window == marker),
        "payload not visible"
    );
    assert_eq!(Address::peek(&first), Some(PAGE), "peek reads the address");
    assert_eq!(Address::peek(b"WAV2"), None, "short input has no address");
}

#[test]
fn size_limits_hold() {
    let big = vec![0_u8; MAX_PAYLOAD + 1];
    assert!(
        matches!(seal(&key(7), &PAGE, &big), Err(VaultError::TooLarge)),
        "limit enforced"
    );
    let largest = HEADER_LEN + padded_len(MAX_PAYLOAD).unwrap() + TAG_LEN;
    assert!(
        largest <= MAX_ENVELOPE,
        "read bound covers the largest envelope"
    );
}

#[test]
fn unpad_is_strict() {
    let mut plain = vec![0_u8; 4096];
    plain[..4].copy_from_slice(&3_u32.to_le_bytes());
    plain[4..7].copy_from_slice(b"abc");
    assert_eq!(
        unpad(&plain).unwrap().as_slice(),
        b"abc",
        "canonical plaintext"
    );
    plain[100] = 1;
    assert!(is_damaged(&unpad(&plain)), "non-zero padding");
    plain[100] = 0;
    assert!(
        is_damaged(&unpad(&plain[..4095])),
        "size is not the Padmé size"
    );
    plain[..4].copy_from_slice(&5000_u32.to_le_bytes());
    assert!(is_damaged(&unpad(&plain)), "length beyond the plaintext");
}

#[test]
fn a_relationship_has_kind_five_and_never_opens_as_a_page() {
    let relation = Address {
        kind: ObjectKind::Relation,
        ..PAGE
    };
    let sealed = seal(&key(7), &relation, b"related").unwrap();
    assert_eq!(sealed[4], 5, "kind byte");
    assert!(is_damaged(&open(&key(7), &PAGE, &sealed)), "not a page");
    let opened = open(&key(7), &relation, &sealed).unwrap();
    assert_eq!(opened.as_slice(), b"related", "round trip");
}

/// What 0.3.0 (`ce87fcf`) lists when it loads a vault: these folders, these kind bytes.
#[test]
fn builds_0_3_0_never_list_the_relationship_or_mark_folders() {
    let released = [
        (ObjectKind::Page, "pages", 1),
        (ObjectKind::Snapshot, "snapshots", 2),
        (ObjectKind::Device, "devices", 3),
    ];
    for (kind, folder, byte) in released {
        assert_eq!(
            (kind.folder(), kind.byte()),
            (Some(folder), byte),
            "{folder} unchanged"
        );
    }
    for (kind, byte) in [(ObjectKind::Relation, 5), (ObjectKind::Mark, 6)] {
        let new = kind.folder().unwrap();
        assert!(
            released.iter().all(|(_, folder, _)| *folder != new),
            "{new}: a folder of its own"
        );
        assert!(
            ObjectKind::from_byte(byte) == Some(kind),
            "{new}: a byte of its own"
        );
    }
}
