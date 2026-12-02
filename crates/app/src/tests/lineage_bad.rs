//! Records whose stamp is missing, outdated or malformed: both versions always stay.

use std::fs;

use serde_json::{Value, json};
use wa_api::{LockVault, SetBridge};
use wa_domain::PageId;
use wa_vault::ObjectKind;
use wa_workspace::demo_page_id;

use super::join::{body, save, unlock};
use super::lineage::{PAGE, count, pair, settle};
use super::remote::Cloud;
use super::{Device, PASSPHRASE};

/// Rewrites records of an open vault without stamping them again.
fn rewrite(device: &Device, pages: &[PageId], change: impl Fn(&mut Value)) {
    let mut inner = device.manager.lock();
    let vault = inner.session.unlocked_mut().unwrap().vault();
    for id in pages {
        let plain = vault.read(ObjectKind::Page, id).unwrap().unwrap();
        let mut record: Value = serde_json::from_slice(&plain).unwrap();
        change(&mut record);
        let bytes = serde_json::to_vec(&record).unwrap();
        vault.write(ObjectKind::Page, id, &bytes).unwrap();
    }
}

fn drop_stamp(record: &mut Value) {
    record.as_object_mut().unwrap().remove("lineage");
}

#[test]
fn a_missing_or_wrong_stamp_proves_nothing_before_or_after_it() {
    let bad = [
        None,
        Some(json!(null)),
        Some(json!({"of": "x", "dots": []})),
        Some(json!({"of": "x", "dots": [["a", 0]]})),
    ];
    for stamp in bad.into_iter().map(Some).chain([None]) {
        let cloud = Cloud::default();
        let (laptop, phone) = pair(&cloud);
        save(&laptop, PAGE, "From the laptop.");
        rewrite(&phone, &[demo_page_id(PAGE)], |record| {
            record["body"] = json!("With a bad stamp.");
            match &stamp {
                Some(Some(stamp)) => record["lineage"] = stamp.clone(),
                Some(None) => drop_stamp(record),
                None => {},
            }
        });
        phone.ask(&LockVault).unwrap();
        unlock(&phone, PASSPHRASE).unwrap();
        assert_eq!(body(&phone, PAGE), "With a bad stamp.", "it still opens");
        phone.manager.lock().live = Some(Box::new(cloud));
        settle(&[&laptop, &phone]);
        for device in [&laptop, &phone] {
            for text in ["From the laptop.", "With a bad stamp."] {
                assert_eq!(count(device, text), 1, "{text} ({stamp:?})");
            }
        }
    }
}

#[test]
fn a_device_note_that_is_not_proven_becomes_a_page() {
    let cloud = Cloud::default();
    let (laptop, phone) = pair(&cloud);
    let note = |text: &str| SetBridge {
        text: text.to_owned(),
        page: None,
    };
    laptop.ask(&note("The note before.")).unwrap();
    settle(&[&laptop, &phone]);
    laptop.ask(&note("The note after.")).unwrap();
    settle(&[&laptop, &phone]);
    assert_eq!(kept_notes(&phone), 0, "a proven change makes no page");
    let device = format!("devices/{}.wa", laptop.manager.lock().device.id);
    let newer = cloud.files().remove(&device).unwrap();
    let file = phone.vault_dir().join(&device);
    assert!(fs::read(&file).unwrap() == newer, "the phone has it");
    {
        let mut inner = laptop.manager.lock();
        let id = inner.device.id;
        let vault = inner.session.unlocked_mut().unwrap().vault();
        let plain = vault.read(ObjectKind::Device, &id).unwrap().unwrap();
        let mut record: Value = serde_json::from_slice(&plain).unwrap();
        record["bridge"]["text"] = json!("Without a stamp.");
        drop_stamp(&mut record);
        let bytes = serde_json::to_vec(&record).unwrap();
        vault.write(ObjectKind::Device, &id, &bytes).unwrap();
    }
    settle(&[&laptop, &phone]);
    assert_eq!(kept_notes(&phone), 1, "the note it replaced is a page");
}

/// Pages made from notes of devices.
fn kept_notes(device: &Device) -> usize {
    let mut inner = device.manager.lock();
    let open = inner.session.unlocked_mut().unwrap();
    let found = open.conflicts.len();
    drop(inner);
    found
}

#[test]
fn unknown_keys_in_a_stamp_survive_a_save_a_restart_and_a_sync() {
    let cloud = Cloud::default();
    let (laptop, phone) = pair(&cloud);
    let later = json!({"deep": [1, {"deeper": true}], "ratio": 0.5});
    rewrite(&laptop, &[demo_page_id(PAGE)], |record| {
        record["lineage"]["later"] = later.clone();
    });
    laptop.ask(&LockVault).unwrap();
    unlock(&laptop, PASSPHRASE).unwrap();
    save(&laptop, PAGE, "Saved over a stamp with more in it.");
    laptop.manager.lock().live = Some(Box::new(cloud));
    settle(&[&laptop, &phone]);
    save(&phone, PAGE, "Saved again on the phone.");
    for device in [&laptop, &phone] {
        let mut inner = device.manager.lock();
        let vault = inner.session.unlocked_mut().unwrap().vault();
        let plain = vault.read(ObjectKind::Page, &demo_page_id(PAGE)).unwrap();
        let record: Value = serde_json::from_slice(&plain.unwrap()).unwrap();
        assert_eq!(record["lineage"]["later"], later, "kept");
    }
}
