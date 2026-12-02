//! Purged pages stay purged, and unsynced edits to them become conflict copies.

use wa_api::{Binder, GetPage, PurgePage, SyncNow, TrashPage, TreeNode};
use wa_workspace::demo_page_id;

use super::join::{body, save, unlock};
use super::remote::Cloud;
use super::{Device, PASSPHRASE};
use crate::fence::Fence;

const PAGE: &str = "s_lamp";

/// A laptop and an unlocked phone; `restarted` drops the phone's Dropbox sign-in.
fn pair(cloud: &Cloud, restarted: bool) -> (Device, Device) {
    let (laptop, _words) = Device::created();
    cloud.link(&laptop).unwrap();
    let mut phone = Device::new(Fence::Dev);
    cloud.link(&phone).unwrap();
    if restarted {
        phone = phone.restart(Fence::Dev);
    }
    unlock(&phone, PASSPHRASE).unwrap();
    (laptop, phone)
}

fn purge(device: &Device) {
    let id = demo_page_id(PAGE);
    device.ask(&TrashPage { id }).unwrap();
    device.ask(&PurgePage { id }).unwrap();
}

fn is_live(device: &Device) -> bool {
    device
        .ask(&GetPage {
            id: demo_page_id(PAGE),
        })
        .is_ok()
}

fn bodies(device: &Device, nodes: &[TreeNode], out: &mut Vec<String>) {
    for node in nodes {
        let id = node.page.id;
        out.push(device.ask(&GetPage { id }).unwrap().page.body);
        bodies(device, &node.children, out);
    }
}

fn holds(device: &Device, text: &str) -> bool {
    let mut found = Vec::new();
    bodies(device, &device.ask(&Binder).unwrap(), &mut found);
    found.iter().any(|body| body == text)
}

#[test]
fn a_purge_wins_over_an_untouched_page_with_or_without_a_base() {
    for (relink, verified) in [(false, true), (true, true), (true, false)] {
        let cloud = Cloud::default();
        let (laptop, phone) = pair(&cloud, relink);
        purge(&laptop);
        laptop.ask(&SyncNow).unwrap();
        let status = match (relink, verified) {
            (false, _) => phone.ask(&SyncNow).unwrap(),
            (true, true) => cloud.link(&phone).unwrap(),
            (true, false) => cloud.link_unverified(&phone).unwrap(),
        };
        laptop.ask(&SyncNow).unwrap();
        assert!(!is_live(&laptop) && !is_live(&phone), "stays purged");
        assert_eq!(status.conflicts, 0, "relink {relink}, {verified}");
    }
}

#[test]
fn unsynced_edits_to_a_purged_page_become_a_conflict_copy() {
    for purge_first in [true, false] {
        let cloud = Cloud::default();
        let (laptop, phone) = pair(&cloud, false);
        purge(&laptop);
        save(&phone, PAGE, "Edited while it was purged elsewhere.");
        let (first, second) = if purge_first {
            (&laptop, &phone)
        } else {
            (&phone, &laptop)
        };
        for device in [first, second, first, second] {
            device.ask(&SyncNow).unwrap();
        }
        for device in [&laptop, &phone] {
            assert!(!is_live(device), "stays purged");
            let kept = holds(device, "Edited while it was purged elsewhere.");
            assert!(kept, "the edit is a visible copy");
        }
    }
}

#[test]
fn a_purged_page_sent_back_by_a_stale_device_is_purged_again() {
    let cloud = Cloud::default();
    let (laptop, _phone) = pair(&cloud, false);
    let path = format!("pages/{}.wa", demo_page_id(PAGE));
    let stale = cloud.files().remove(&path).unwrap();
    purge(&laptop);
    laptop.ask(&SyncNow).unwrap();
    cloud.store(&path, &stale);
    laptop.ask(&SyncNow).unwrap();
    assert!(!is_live(&laptop), "stays purged");
    assert!(cloud.files().get(&path) != Some(&stale), "sent again");
}

#[test]
fn relinking_the_same_location_keeps_the_newer_text_in_place() {
    let cloud = Cloud::default();
    let (laptop, phone) = pair(&cloud, true);
    save(&laptop, PAGE, "Newer laptop text");
    laptop.ask(&SyncNow).unwrap();
    let status = cloud.link(&phone).unwrap();
    laptop.ask(&SyncNow).unwrap();
    assert_eq!(status.conflicts, 0, "the phone never edited it");
    for device in [&laptop, &phone] {
        assert_eq!(body(device, PAGE), "Newer laptop text");
    }
}
