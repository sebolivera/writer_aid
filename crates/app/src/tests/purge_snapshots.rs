//! A purge takes the page's snapshots with it on every device and on the remote, through
//! markers (ADR 0016); other snapshots stay, and nothing comes back as a copy.

use std::collections::BTreeMap;
use std::fs;

use serde_json::Value;
use wa_api::{ListSnapshots, PurgePage, RestorePage, SyncNow, TakeSnapshot, TrashPage};
use wa_domain::{Id, PageId};
use wa_vault::ObjectKind;
use wa_workspace::demo_page_id;

use super::join::{save, unlock};
use super::remote::Cloud;
use super::{Device, PASSPHRASE, contains};
use crate::fence::Fence;

const PAGE: &str = "s_lamp";
const OTHER: &str = "s_supper";
const SECRET: &str = "Synthetic text only the snapshot holds.";

fn pair(cloud: &Cloud) -> (Device, Device) {
    let (laptop, _words) = Device::created();
    cloud.link(&laptop).unwrap();
    let phone = Device::new(Fence::Dev);
    cloud.link(&phone).unwrap();
    unlock(&phone, PASSPHRASE).unwrap();
    (laptop, phone)
}

fn take(device: &Device, page: &str) {
    let id = demo_page_id(page);
    let label = "Synthetic label".to_owned();
    device.ask(&TakeSnapshot { id, label }).unwrap();
}

/// The laptop gives the page a text only it and its snapshots hold, and both devices
/// sync it.
fn written(cloud: &Cloud) -> (Device, Device) {
    let (laptop, phone) = pair(cloud);
    save(&laptop, PAGE, SECRET);
    assert_eq!(rounds(&[&laptop, &phone]), 0);
    (laptop, phone)
}

fn purge(device: &Device) {
    let id = demo_page_id(PAGE);
    device.ask(&TrashPage { id }).unwrap();
    device.ask(&PurgePage { id }).unwrap();
}

fn listed(device: &Device, page: &str) -> usize {
    let id = demo_page_id(page);
    device.ask(&ListSnapshots { id }).unwrap().len()
}

/// Rounds in turn; answers the most conflicts any of them reported.
fn rounds(devices: &[&Device]) -> u32 {
    let mut most = 0;
    for _ in 0..2 {
        for device in devices {
            most = most.max(device.ask(&SyncNow).unwrap().conflicts);
        }
    }
    most
}

/// Every snapshot file of `page` on `device`, decrypted, by vault path.
fn snapshot_files(device: &Device, page: PageId) -> BTreeMap<String, Value> {
    let mut inner = device.manager.lock();
    let vault = inner.session.unlocked_mut().unwrap().vault();
    let mut found = BTreeMap::new();
    for raw in vault.list(ObjectKind::Snapshot).unwrap() {
        let id = Id::<()>::from_bytes(raw);
        let plain = vault.read(ObjectKind::Snapshot, &id).unwrap().unwrap();
        let record: Value = serde_json::from_slice(&plain).unwrap();
        if record["page"] == page.to_string() {
            found.insert(format!("snapshots/{id}.wa"), record);
        }
    }
    found
}

/// Every snapshot of the purged page is a marker, here and on the remote, holding no
/// writing; the remote holds exactly this device's files.
fn all_markers(device: &Device, cloud: &Cloud) -> usize {
    let files = snapshot_files(device, demo_page_id(PAGE));
    let remote = cloud.files();
    for (path, record) in &files {
        assert_eq!(record["state"], "gone", "{path}");
        let mut keys: Vec<&str> = record
            .as_object()
            .unwrap()
            .keys()
            .map(String::as_str)
            .collect();
        keys.sort_unstable();
        assert_eq!(
            keys,
            ["deleted", "id", "lineage", "page", "state"],
            "no writing"
        );
        let plain = serde_json::to_vec(record).unwrap();
        assert!(!contains(&plain, SECRET.as_bytes()), "no text");
        let here = fs::read(device.vault_dir().join(path)).unwrap();
        assert!(
            remote.get(path) == Some(&here),
            "{path}: the same on the remote"
        );
    }
    files.len()
}

fn no_copy_holds_the_text(device: &Device) {
    let mut inner = device.manager.lock();
    let vault = inner.session.unlocked_mut().unwrap().vault();
    for raw in vault.list(ObjectKind::Page).unwrap() {
        let plain = vault.read(ObjectKind::Page, &Id::<()>::from_bytes(raw));
        let plain = plain.unwrap().unwrap();
        assert!(!contains(&plain, SECRET.as_bytes()), "nothing came back");
    }
}

#[test]
fn a_purge_takes_every_snapshot_of_the_page_off_both_devices_and_the_remote() {
    let cloud = Cloud::default();
    let (laptop, phone) = written(&cloud);
    take(&laptop, PAGE);
    take(&phone, PAGE);
    take(&phone, OTHER);
    assert_eq!(rounds(&[&laptop, &phone]), 0);
    assert_eq!(listed(&laptop, PAGE), 2, "both snapshots arrived");
    purge(&laptop);
    assert_eq!(rounds(&[&laptop, &phone]), 0, "no conflict");
    for device in [&laptop, &phone] {
        assert_eq!(all_markers(device, &cloud), 2, "the phone's own one too");
        assert_eq!(listed(device, OTHER), 1, "other pages keep theirs");
        no_copy_holds_the_text(device);
    }
}

#[test]
fn a_snapshot_taken_before_hearing_of_the_purge_goes_too() {
    let cloud = Cloud::default();
    let (laptop, phone) = written(&cloud);
    purge(&laptop);
    take(&phone, PAGE);
    assert_eq!(rounds(&[&laptop, &phone, &laptop]), 0, "no conflict");
    for device in [&laptop, &phone] {
        assert_eq!(all_markers(device, &cloud), 1, "the late one is a marker");
        no_copy_holds_the_text(device);
    }
}

#[test]
fn two_devices_purging_at_once_agree_without_copies() {
    let cloud = Cloud::default();
    let (laptop, phone) = written(&cloud);
    take(&laptop, PAGE);
    take(&phone, PAGE);
    assert_eq!(rounds(&[&laptop, &phone]), 0);
    purge(&laptop);
    purge(&phone);
    assert_eq!(rounds(&[&phone, &laptop]), 0, "no conflict copy");
    for device in [&laptop, &phone] {
        assert_eq!(all_markers(device, &cloud), 2);
        no_copy_holds_the_text(device);
    }
}

#[test]
fn restoring_from_the_trash_before_a_purge_keeps_the_snapshots_everywhere() {
    let cloud = Cloud::default();
    let (laptop, phone) = pair(&cloud);
    take(&laptop, PAGE);
    let id = demo_page_id(PAGE);
    laptop.ask(&TrashPage { id }).unwrap();
    laptop.ask(&RestorePage { id }).unwrap();
    assert_eq!(rounds(&[&laptop, &phone]), 0);
    for device in [&laptop, &phone] {
        assert_eq!(listed(device, PAGE), 1, "kept");
    }
}
