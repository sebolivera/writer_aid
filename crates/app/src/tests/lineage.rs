//! Page lineage: text is only replaced by a version proven to be built on it.

use std::fs;

use wa_api::{
    Binder, EditableMeta, GetPage, GetSession, ListSnapshots, LockVault, MovePage, RecoverVault,
    RestorePage, RestoreSnapshot, SaveMeta, SyncNow, TakeSnapshot, TrashPage, TreeNode,
};
use wa_vault::fsx;
use wa_workspace::demo_page_id;

use super::join::{save, unlock, write};
use super::remote::Cloud;
use super::{Device, PASSPHRASE};
use crate::fence::Fence;

/// The demo page the tests edit.
pub(super) const PAGE: &str = "s_lamp";

/// A laptop and a phone, both open and synced.
pub(super) fn pair(cloud: &Cloud) -> (Device, Device) {
    let (laptop, _words) = Device::created();
    cloud.link(&laptop).unwrap();
    let phone = Device::new(Fence::Dev);
    cloud.link(&phone).unwrap();
    unlock(&phone, PASSPHRASE).unwrap();
    (laptop, phone)
}

fn bodies(device: &Device, nodes: &[TreeNode]) -> Vec<String> {
    let mut found = Vec::new();
    for node in nodes {
        let id = node.page.id;
        found.push(device.ask(&GetPage { id }).unwrap().page.body);
        found.extend(bodies(device, &node.children));
    }
    found
}

/// How often `text` is the body of a page in the binder.
pub(super) fn count(device: &Device, text: &str) -> usize {
    let binder = device.ask(&Binder).unwrap();
    let found = bodies(device, &binder);
    found.iter().filter(|body| *body == text).count()
}

#[test]
fn a_stale_copy_put_back_and_edited_never_replaces_newer_text() {
    let cloud = Cloud::default();
    let (laptop, phone) = pair(&cloud);
    save(&laptop, PAGE, "The newest text, already synced.");
    laptop.ask(&SyncNow).unwrap();
    cloud.discard(&format!("pages/{}.wa", demo_page_id(PAGE)));
    phone.manager.clock.advance(5_000);
    phone.manager.lock().live = Some(Box::new(cloud));
    // The phone never saw the newest text: its remote lost the file first.
    phone.ask(&SyncNow).unwrap();
    save(&phone, PAGE, "Edited from the stale copy.");
    phone.ask(&SyncNow).unwrap();
    for device in [&laptop, &phone, &laptop, &phone] {
        device.ask(&SyncNow).unwrap();
    }
    for device in [&laptop, &phone] {
        for text in [
            "The newest text, already synced.",
            "Edited from the stale copy.",
        ] {
            assert_eq!(count(device, text), 1, "{text}");
        }
    }
}

/// Every device syncs until nothing changes any more.
pub(super) fn settle(devices: &[&Device]) {
    for _ in 0..3 {
        for device in devices {
            device.ask(&SyncNow).unwrap();
        }
    }
}

#[test]
fn a_restored_backup_never_reuses_a_name_for_other_text() {
    let cloud = Cloud::default();
    let (laptop, phone) = pair(&cloud);
    let page = format!("pages/{}.wa", demo_page_id(PAGE));
    save(&laptop, PAGE, "Before the backup.");
    settle(&[&laptop, &phone]);
    let backup = fs::read(laptop.vault_dir().join(&page)).unwrap();
    save(&laptop, PAGE, "After the backup, synced.");
    settle(&[&laptop, &phone]);
    laptop.ask(&LockVault).unwrap();
    fsx::write_atomic(&laptop.vault_dir().join(&page), &backup).unwrap();
    unlock(&laptop, PASSPHRASE).unwrap();
    for text in [
        "Edited once after restoring.",
        "Edited again after restoring.",
    ] {
        save(&laptop, PAGE, text);
    }
    cloud.link(&laptop).unwrap();
    phone.manager.lock().live = Some(Box::new(cloud));
    settle(&[&laptop, &phone]);
    for device in [&laptop, &phone] {
        for text in ["After the backup, synced.", "Edited again after restoring."] {
            assert_eq!(count(device, text), 1, "{text}");
        }
    }
}

#[test]
fn every_kind_of_change_is_proven_to_the_other_device() {
    let cloud = Cloud::default();
    let (laptop, phone) = pair(&cloud);
    let id = demo_page_id(PAGE);
    let label = "kept".to_owned();
    laptop.ask(&TakeSnapshot { id, label }).unwrap();
    let meta = EditableMeta {
        title: "Renamed".to_owned(),
        status: None,
        synopsis: "New".to_owned(),
        tags: Vec::new(),
        aliases: Vec::new(),
        fields: std::collections::BTreeMap::new(),
        story_date: Some(wa_domain::StoryDate::on(3)),
    };
    let base = EditableMeta::of(&laptop.ask(&GetPage { id }).unwrap().page.meta);
    laptop.ask(&SaveMeta { id, meta, base }).unwrap();
    settle(&[&laptop, &phone]);
    let snapshot = phone.ask(&ListSnapshots { id }).unwrap()[0].id;
    phone.ask(&RestoreSnapshot { snapshot }).unwrap();
    settle(&[&phone, &laptop]);
    laptop.ask(&TrashPage { id }).unwrap();
    settle(&[&laptop, &phone]);
    phone.ask(&RestorePage { id }).unwrap();
    settle(&[&phone, &laptop]);
    let parent = None;
    let before = None;
    laptop.ask(&MovePage { id, parent, before }).unwrap();
    settle(&[&laptop, &phone]);
    for device in [&laptop, &phone] {
        let status = device.ask(&GetSession).unwrap().sync.unwrap();
        assert_eq!((status.conflicts, status.pending), (0, 0), "no copies");
    }
    let binder = laptop.ask(&Binder).unwrap();
    assert_eq!(phone.ask(&Binder).unwrap(), binder, "the same");
}

#[test]
fn recovery_with_the_words_keeps_the_lineage() {
    let cloud = Cloud::default();
    let laptop = Device::new(Fence::Release);
    let passphrase = PASSPHRASE.to_owned();
    let created = laptop.ask(&wa_api::CreateVault { passphrase }).unwrap();
    cloud.link(&laptop).unwrap();
    let id = laptop.ask(&Binder).unwrap()[0].page.id;
    fs::remove_file(laptop.vault_dir().join("vault.json")).unwrap();
    let laptop = laptop.restart(Fence::Release);
    let phrase = created.recovery_phrase;
    let new_passphrase = "a brand new recovery passphrase".to_owned();
    laptop
        .ask(&RecoverVault {
            phrase,
            new_passphrase,
        })
        .unwrap();
    write(&laptop, id, "Written after recovering.");
    let status = cloud.link(&laptop).unwrap();
    assert_eq!((status.conflicts, status.pending), (0, 0), "{status:?}");
}

#[test]
fn a_new_passphrase_from_elsewhere_never_hides_text_from_an_open_editor() {
    let cloud = Cloud::default();
    let (laptop, phrase) = Device::created();
    cloud.link(&laptop).unwrap();
    let phone = Device::new(Fence::Dev);
    cloud.link(&phone).unwrap();
    unlock(&phone, PASSPHRASE).unwrap();
    let id = demo_page_id(PAGE);
    let shown = phone.ask(&GetPage { id }).unwrap().page;
    let (base, time) = (shown.body, shown.meta.updated);
    save(&laptop, PAGE, "Synced from the laptop.");
    // The laptop's clock is such that both versions carry the same time.
    {
        let mut inner = laptop.manager.lock();
        let vault = inner.session.unlocked_mut().unwrap().vault();
        let plain = vault
            .read(wa_vault::ObjectKind::Page, &id)
            .unwrap()
            .unwrap();
        let mut record: serde_json::Value = serde_json::from_slice(&plain).unwrap();
        record["meta"]["updated"] = serde_json::to_value(time).unwrap();
        let bytes = serde_json::to_vec(&record).unwrap();
        vault
            .write(wa_vault::ObjectKind::Page, &id, &bytes)
            .unwrap();
    }
    let new_passphrase = "a brand new recovery passphrase".to_owned();
    laptop
        .ask(&RecoverVault {
            phrase,
            new_passphrase,
        })
        .unwrap();
    cloud.link(&laptop).unwrap();
    phone.ask(&SyncNow).unwrap();
    let body = "Typed over the old text.".to_owned();
    phone.ask(&wa_api::SaveBody { id, body, base }).unwrap();
    assert_eq!(count(&phone, "Synced from the laptop."), 1, "kept");
}

#[cfg(unix)]
#[test]
fn a_write_that_may_have_landed_never_shares_its_name() {
    let (device, _words) = Device::created();
    let own = || {
        let mut inner = device.manager.lock();
        let vault = inner.session.unlocked_mut().unwrap().vault();
        let id = demo_page_id(PAGE);
        let plain = vault.read(wa_vault::ObjectKind::Page, &id).unwrap();
        let record: serde_json::Value = serde_json::from_slice(&plain.unwrap()).unwrap();
        let dots = record["lineage"]["dots"].as_array().unwrap().clone();
        dots.last().unwrap()[0].clone()
    };
    save(&device, PAGE, "One.");
    let chain = own();
    save(&device, PAGE, "Two.");
    assert_eq!(own(), chain, "an unbroken chain goes on");
    let mut editor = super::editor::Editor::open(&device);
    editor.type_text("Three, refused.");
    super::editor::disk(&device, false);
    editor.pump(&device);
    super::editor::disk(&device, true);
    editor.pump(&device);
    assert_ne!(own(), chain, "a failed write starts a new one");
}
