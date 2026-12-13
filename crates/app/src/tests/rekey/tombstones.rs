//! Retired passphrases need the vault key's proof (ADR 0020): a tombstone forged by
//! someone who can only write to the sync place retires nothing, and a device that syncs
//! while locked takes a new passphrase without dropping any until it has the key.

use sha2::{Digest as _, Sha256};
use wa_api::LockVault;
use wa_sync::FORMAT3_DIR;
use wa_vault::HEADER_FILE;

use super::super::Device;
use super::super::lineage::pair;
use super::super::remote::Cloud;
use super::flow::{confirm, start};
use super::{NEW, relock, sync};

const OTHER: &str = "synthetic passphrase changed on the laptop";
const PHONE: &str = "synthetic passphrase changed on the phone";

/// Laptop re-keyed under [`NEW`], phone followed; both open.
fn rekeyed(cloud: &Cloud) -> (Device, Device) {
    let (laptop, phone) = pair(cloud);
    start(&laptop).unwrap();
    confirm(&laptop);
    sync(&phone, cloud);
    relock(&phone, NEW).unwrap();
    sync(&phone, cloud);
    (laptop, phone)
}

/// The id a keyslot has in `retired`.
fn slot_id(slot: &serde_json::Value) -> String {
    let bytes = |key: &str| {
        let text = slot[key].as_str().unwrap().as_bytes();
        let digit = |c: u8| char::from(c).to_digit(16).unwrap();
        let pairs = text
            .chunks(2)
            .map(|pair| pair.iter().fold(0, |sum, c| sum * 16 + digit(*c)));
        pairs
            .map(|value| u8::try_from(value).unwrap())
            .collect::<Vec<u8>>()
    };
    let mut hash = Sha256::new();
    hash.update(bytes("nonce"));
    hash.update(bytes("wrapped_key"));
    let digest = hash.finalize();
    let hex = |nibble: u8| char::from_digit(u32::from(nibble), 16).unwrap();
    digest[..16]
        .iter()
        .flat_map(|byte| [hex(byte >> 4), hex(byte & 15)])
        .collect()
}

#[test]
fn a_forged_tombstone_in_the_place_retires_no_passphrase() {
    let cloud = Cloud::default();
    let (laptop, phone) = rekeyed(&cloud);
    cloud.cut_after(0);
    for (device, new) in [(&laptop, OTHER), (&phone, PHONE)] {
        let call = wa_api::ChangePassphrase {
            current: NEW.to_owned(),
            new: new.to_owned(),
        };
        device.ask(&call).unwrap();
    }
    cloud.heal();
    for device in [&laptop, &phone, &laptop] {
        sync(device, &cloud);
    }
    let path = format!("{FORMAT3_DIR}/{HEADER_FILE}");
    let mut header: serde_json::Value = serde_json::from_slice(&cloud.raw()[&path]).unwrap();
    let slots = header["keyslots"].as_array().unwrap().clone();
    assert_eq!(slots.len(), 2, "both new passphrases");
    let forged = serde_json::json!({ "id": slot_id(&slots[1]), "tag": "00".repeat(16) });
    header["keyslots"] = serde_json::json!([slots[0]]);
    header["retired"].as_array_mut().unwrap().push(forged);
    cloud.store_raw(&path, &serde_json::to_vec(&header).unwrap());
    for device in [&phone, &laptop, &phone] {
        sync(device, &cloud);
    }
    for device in [&laptop, &phone] {
        relock(device, OTHER).unwrap();
        relock(device, PHONE).unwrap();
    }
    let healed: serde_json::Value = serde_json::from_slice(&cloud.raw()[&path]).unwrap();
    assert_eq!(
        healed["keyslots"].as_array().unwrap().len(),
        2,
        "the place heals"
    );
}

#[test]
fn a_locked_device_takes_a_new_passphrase_from_the_place() {
    let cloud = Cloud::default();
    let (laptop, phone) = rekeyed(&cloud);
    phone.ask(&LockVault).unwrap();
    laptop
        .ask(&wa_api::ChangePassphrase {
            current: NEW.to_owned(),
            new: OTHER.to_owned(),
        })
        .unwrap();
    sync(&phone, &cloud);
    super::super::join::unlock(&phone, OTHER).unwrap();
    sync(&phone, &cloud);
    assert!(
        relock(&phone, NEW).is_err(),
        "retired once the key checked it"
    );
    relock(&phone, OTHER).unwrap();
}

#[test]
fn a_forged_tombstone_met_while_locked_is_dropped_at_the_next_round() {
    let cloud = Cloud::default();
    let (laptop, phone) = rekeyed(&cloud);
    phone.ask(&LockVault).unwrap();
    let path = format!("{FORMAT3_DIR}/{HEADER_FILE}");
    let mut header: serde_json::Value = serde_json::from_slice(&cloud.raw()[&path]).unwrap();
    let forged =
        serde_json::json!([{ "id": slot_id(&header["keyslots"][0]), "tag": "00".repeat(16) }]);
    header["retired"] = forged;
    cloud.store_raw(&path, &serde_json::to_vec(&header).unwrap());
    sync(&phone, &cloud);
    super::super::join::unlock(&phone, NEW).unwrap();
    sync(&phone, &cloud);
    let here = std::fs::read(phone.vault_dir().join(HEADER_FILE)).unwrap();
    let here: serde_json::Value = serde_json::from_slice(&here).unwrap();
    assert!(here.get("retired").is_none(), "dropped here: {here}");
    sync(&laptop, &cloud);
    relock(&laptop, NEW).unwrap();
}
