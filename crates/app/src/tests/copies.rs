//! A conflict copy only protects a text while it still holds exactly that text.

use std::collections::BTreeSet;
use std::fs;

use wa_api::{LockVault, PurgePage, SyncNow, TrashPage};
use wa_domain::{Id, PageId};
use wa_vault::ObjectKind;

use super::editor::Editor;
use super::join::{body, save, unlock, write};
use super::lineage::{PAGE, pair, settle};
use super::remote::Cloud;
use super::{Device, PASSPHRASE};

/// Every page body on disk.
pub(super) fn texts(device: &Device) -> BTreeSet<String> {
    let mut inner = device.manager.lock();
    let vault = inner.session.unlocked_mut().unwrap().vault();
    let ids = vault.list(ObjectKind::Page).unwrap();
    let records = ids.into_iter().filter_map(|raw| {
        let id: PageId = Id::from_bytes(raw);
        let plain = vault.read(ObjectKind::Page, &id).ok()??;
        let record: serde_json::Value = serde_json::from_slice(&plain).ok()?;
        record["body"].as_str().map(str::to_owned)
    });
    records.collect()
}

/// The phone keeps the laptop's text as a copy, uploads that, and is cut off before it
/// sends its own version. Then `act` deals with the copy on the laptop, and all sync.
fn copy_dealt_with(act: impl Fn(&Device, PageId)) -> [Device; 2] {
    for cut in 1..40 {
        let cloud = Cloud::default();
        let (laptop, phone) = pair(&cloud);
        save(&laptop, PAGE, "LAPTOP LIVE TEXT");
        laptop.ask(&SyncNow).unwrap();
        save(&phone, PAGE, "PHONE OFFLINE EDIT");
        cloud.cut_after(cut);
        phone.ask(&SyncNow).unwrap();
        cloud.heal();
        laptop.ask(&SyncNow).unwrap();
        let copy = {
            let mut inner = laptop.manager.lock();
            let open = inner.session.unlocked_mut().unwrap();
            open.conflicts.first().copied()
        };
        if let (Some(copy), "LAPTOP LIVE TEXT") = (copy, body(&laptop, PAGE).as_str()) {
            act(&laptop, copy);
            settle(&[&laptop, &phone]);
            return [laptop, phone];
        }
    }
    panic!("the copy never arrived before the version that replaces the original");
}

fn assert_kept(devices: &[Device; 2]) {
    for device in devices {
        assert!(texts(device).contains("LAPTOP LIVE TEXT"), "lost");
    }
}

#[test]
fn a_copy_edited_before_the_original_is_replaced_does_not_count() {
    assert_kept(&copy_dealt_with(|device, id| {
        write(device, id, "reused as scratch");
    }));
}

#[test]
fn a_copy_purged_before_the_original_is_replaced_does_not_count() {
    assert_kept(&copy_dealt_with(|device, id| {
        device.ask(&TrashPage { id }).unwrap();
        device.ask(&PurgePage { id }).unwrap();
    }));
}

#[test]
fn a_copy_in_the_trash_still_holds_its_text() {
    assert_kept(&copy_dealt_with(|device, id| {
        device.ask(&TrashPage { id }).unwrap();
    }));
}

#[test]
fn a_stale_save_claims_nothing_that_could_outlive_its_copy() {
    let cloud = Cloud::default();
    let (laptop, phone) = pair(&cloud);
    let mut editor = Editor::open(&laptop);
    save(&phone, PAGE, "From the phone.");
    settle(&[&phone, &laptop]);
    editor.type_text("Typed over the old text.");
    editor.pump(&laptop);
    let copy = {
        let mut inner = laptop.manager.lock();
        let open = inner.session.unlocked_mut().unwrap();
        *open.conflicts.first().unwrap()
    };
    laptop.ask(&LockVault).unwrap();
    fs::remove_file(laptop.vault_dir().join(format!("pages/{copy}.wa"))).unwrap();
    unlock(&laptop, PASSPHRASE).unwrap();
    cloud.link(&laptop).unwrap();
    settle(&[&laptop, &phone]);
    for device in [&laptop, &phone] {
        assert!(texts(device).contains("From the phone."), "lost");
    }
}
