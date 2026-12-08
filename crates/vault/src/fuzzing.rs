//! Entry points for the `cargo fuzz` targets in `crates/vault/fuzz`; built only with `--cfg fuzzing`.

use wa_domain::VaultId;

use crate::envelope::{self, Address, ObjectKind};
use crate::header::{Header, Profile};
use crate::keys::MasterKey;
use crate::padding::MAX_PAYLOAD;

const KINDS: [ObjectKind; 5] = [
    ObjectKind::Page,
    ObjectKind::Snapshot,
    ObjectKind::Device,
    ObjectKind::Secret,
    ObjectKind::Relation,
];

/// Opens `data` as every kind of envelope, then seals it, opens it back and flips one bit.
///
/// Returns `false` when an invariant breaks: bytes open as two kinds, a round trip
/// changes the payload, or a flipped bit goes unnoticed.
pub fn open_envelope(data: &[u8]) -> bool {
    let vault = [1; 16];
    let Ok(key) =
        MasterKey::from_bytes(&[7; 32]).object_key(&VaultId::from_bytes(vault), Profile::Synthetic)
    else {
        return false;
    };
    let address = |kind| Address {
        kind,
        vault,
        object: [2; 16],
    };
    let opened = KINDS
        .into_iter()
        .filter(|kind| envelope::open(&key, &address(*kind), data).is_ok());
    if opened.count() > 1 {
        return false;
    }
    let page = address(ObjectKind::Page);
    let Ok(mut sealed) = envelope::seal(&key, &page, data) else {
        return data.len() > MAX_PAYLOAD;
    };
    if !envelope::open(&key, &page, &sealed).is_ok_and(|plain| plain.as_slice() == data) {
        return false;
    }
    let seed = data.iter().fold(data.len(), |acc, byte| {
        acc.wrapping_mul(31) ^ usize::from(*byte)
    });
    let position = seed % (sealed.len() * 8);
    if let Some(byte) = sealed.get_mut(position / 8) {
        *byte ^= 1 << (position % 8);
    }
    envelope::open(&key, &page, &sealed).is_err()
}

/// Parses `data` as `vault.json`; whatever parses must survive a write and a re-parse.
pub fn parse_header(data: &[u8]) -> bool {
    Header::parse(data).map_or(true, |header| {
        header
            .to_json()
            .ok()
            .and_then(|json| Header::parse(&json).ok())
            == Some(header)
    })
}
