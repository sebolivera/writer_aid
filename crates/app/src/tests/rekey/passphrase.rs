//! A passphrase change without a re-key (A), on a re-keyed vault: the old passphrase stops
//! opening every synced copy, two changes at once both keep theirs, and an old header put
//! back never brings one back.

use wa_api::{ChangePassphrase, RecoverVault};
use wa_sync::FORMAT3_DIR;
use wa_vault::HEADER_FILE;

use super::super::Device;
use super::super::lineage::pair;
use super::super::remote::Cloud;
use super::flow::{confirm, start};
use super::{NEW, relock, sync};
use crate::tests::PASSPHRASE;

fn change(device: &Device, current: &str, new: &str) -> Result<(), wa_api::ApiError> {
    device.ask(&ChangePassphrase {
        current: current.to_owned(),
        new: new.to_owned(),
    })
}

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

const LAPTOP: &str = "synthetic passphrase chosen on the laptop";
const PHONE: &str = "synthetic passphrase chosen on the phone";

#[test]
fn a_format_2_vault_needs_a_rekey_to_change_its_passphrase() {
    let cloud = Cloud::default();
    let (laptop, _phone) = pair(&cloud);
    assert!(change(&laptop, PASSPHRASE, LAPTOP).is_err());
}

#[test]
fn the_old_passphrase_stops_opening_every_synced_copy() {
    let cloud = Cloud::default();
    let (laptop, phone) = rekeyed(&cloud);
    let wrong = change(&laptop, "not the passphrase at all", LAPTOP);
    assert!(
        matches!(wrong, Err(wa_api::ApiError::BadSecret)),
        "{wrong:?}"
    );
    change(&laptop, NEW, LAPTOP).unwrap();
    sync(&phone, &cloud);
    assert!(relock(&phone, NEW).is_err(), "retired everywhere");
    relock(&phone, LAPTOP).unwrap();
}

#[test]
fn two_changes_at_once_keep_both_new_passphrases() {
    let cloud = Cloud::default();
    let (laptop, phone) = rekeyed(&cloud);
    cloud.cut_after(0);
    change(&laptop, NEW, LAPTOP).unwrap();
    change(&phone, NEW, PHONE).unwrap();
    cloud.heal();
    for device in [&laptop, &phone, &laptop] {
        sync(device, &cloud);
    }
    for device in [&laptop, &phone] {
        assert!(relock(device, NEW).is_err(), "the old one goes");
        relock(device, LAPTOP).unwrap();
        relock(device, PHONE).unwrap();
    }
}

#[test]
fn a_recovery_then_a_change_and_an_old_header_put_back_bring_nothing_back() {
    let cloud = Cloud::default();
    let (laptop, phone) = rekeyed(&cloud);
    let header = format!("{FORMAT3_DIR}/{HEADER_FILE}");
    let old = cloud.raw()[&header].clone();
    let words = laptop.ask(&wa_api::GetNewWords).ok();
    assert!(words.is_none(), "confirmed words are not shown again");
    let phrase = recovery_words(&laptop);
    phone.ask(&wa_api::LockVault).unwrap();
    phone
        .ask(&RecoverVault {
            phrase,
            new_passphrase: PHONE.to_owned(),
        })
        .unwrap();
    change(&phone, PHONE, LAPTOP).unwrap();
    cloud.store_raw(&header, &old);
    for device in [&laptop, &phone, &laptop] {
        sync(device, &cloud);
    }
    for device in [&laptop, &phone] {
        for gone in [NEW, PHONE] {
            assert!(relock(device, gone).is_err(), "{gone} stays retired");
        }
        relock(device, LAPTOP).unwrap();
    }
}

/// The 24 words of the vault open on `device`.
fn recovery_words(device: &Device) -> Vec<String> {
    let mut inner = device.manager.lock();
    let vault = inner.session.unlocked_mut().unwrap().vault();
    let phrase = wa_vault::recovery_phrase(vault);
    phrase.words().split(' ').map(str::to_owned).collect()
}
