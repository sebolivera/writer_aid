//! Review 4: saves to purged pages get exactly one rescue page each, across lost
//! replies, locks and devices.

use serde_json::Value;
use wa_api::{LockVault, PurgePage, TrashPage};
use wa_domain::{Id, PageId};
use wa_vault::ObjectKind;
use wa_workspace::demo_page_id;

use super::editor::Editor;
use super::join::unlock;
use super::lineage::{PAGE, pair, settle};
use super::remote::Cloud;
use super::{Device, PASSPHRASE};
use crate::fence::Fence;

fn records(device: &Device) -> Vec<Value> {
    let mut inner = device.manager.lock();
    let vault = inner.session.unlocked_mut().unwrap().vault();
    let ids = vault.list(ObjectKind::Page).unwrap();
    let found = ids.into_iter().filter_map(|raw| {
        let plain = vault
            .read(ObjectKind::Page, &Id::<()>::from_bytes(raw))
            .ok()??;
        serde_json::from_slice::<Value>(&plain).ok()
    });
    found.filter(|record| record["state"] == "live").collect()
}

fn is_tagged(r: &Value) -> bool {
    r["meta"]["tags"]
        .as_array()
        .cloned()
        .unwrap_or_default()
        .iter()
        .any(|t| t == "conflict")
}

fn holding(device: &Device, text: &str) -> usize {
    records(device).iter().filter(|r| r["body"] == text).count()
}

fn tagged(device: &Device) -> usize {
    records(device).iter().filter(|r| is_tagged(r)).count()
}

fn purge(device: &Device, id: PageId) {
    device.ask(&TrashPage { id }).unwrap();
    device.ask(&PurgePage { id }).unwrap();
}

fn third(cloud: &Cloud) -> Device {
    let tablet = Device::new(Fence::Dev);
    cloud.link(&tablet).unwrap();
    unlock(&tablet, PASSPHRASE).unwrap();
    tablet
}

#[test]
fn a_rescue_page_purged_elsewhere_rescues_again_and_loses_nothing() {
    let cloud = Cloud::default();
    let (laptop, phone) = pair(&cloud);
    let mut editor = Editor::open(&laptop);
    purge(&phone, demo_page_id(PAGE));
    settle(&[&phone, &laptop]);
    editor.type_text("ONE");
    editor.pump(&laptop);
    let first = editor.id();
    assert_ne!(first, demo_page_id(PAGE));
    settle(&[&laptop, &phone]);
    purge(&phone, first);
    settle(&[&phone, &laptop]);
    for t in ["TWO", "THREE", "FOUR"] {
        editor.type_text(t);
        editor.pump(&laptop);
    }
    assert!(editor.queue.idle());
    settle(&[&laptop, &phone]);
    for d in [&laptop, &phone] {
        assert_eq!(holding(d, "FOUR"), 1);
        assert_eq!(tagged(d), 1, "only the second rescue is live");
    }
}

#[test]
fn several_pages_purged_at_once_each_get_one_rescue() {
    let cloud = Cloud::default();
    let (laptop, phone) = pair(&cloud);
    let mut editor = Editor::open(&laptop);
    let pages = ["s_lamp", "s_arrival", "s_flats"].map(demo_page_id);
    for (n, id) in pages.iter().enumerate() {
        editor.switch(&laptop, *id);
        editor.type_text(&format!("UNSAVED {n}"));
    }
    for id in pages {
        purge(&phone, id);
    }
    settle(&[&phone, &laptop]);
    editor.pump(&laptop);
    assert!(editor.queue.idle(), "all stored");
    for n in 0..3 {
        assert_eq!(holding(&laptop, &format!("UNSAVED {n}")), 1, "{n}");
    }
    assert_eq!(tagged(&laptop), 3);
    editor.type_text("MORE ON THE LAST");
    editor.pump(&laptop);
    assert_eq!(tagged(&laptop), 3);
}

#[test]
fn purged_while_the_save_is_in_flight() {
    let cloud = Cloud::default();
    let (laptop, phone) = pair(&cloud);
    let mut editor = Editor::open(&laptop);
    editor.type_text("IN FLIGHT");
    let job = editor.queue.take().unwrap();
    purge(&phone, demo_page_id(PAGE));
    settle(&[&phone, &laptop]);
    editor.type_text("TYPED DURING");
    editor.send(&laptop, &job);
    editor.pump(&laptop);
    assert!(editor.queue.idle());
    assert_eq!(holding(&laptop, "TYPED DURING"), 1);
    assert_eq!(tagged(&laptop), 1);
}

#[test]
fn reply_lost_after_the_rescue_write_then_retried() {
    let cloud = Cloud::default();
    let (laptop, phone) = pair(&cloud);
    let mut editor = Editor::open(&laptop);
    purge(&phone, demo_page_id(PAGE));
    settle(&[&phone, &laptop]);
    editor.type_text("REPLY LOST");
    let job = editor.queue.take().unwrap();
    let wa_api::saving::Job::Body(call) = &job else {
        panic!("a body save");
    };
    let first = laptop.ask(call).unwrap().moved_to.unwrap();
    editor.queue.finished(&job, false);
    laptop.ask(&LockVault).unwrap();
    unlock(&laptop, PASSPHRASE).unwrap();
    editor.type_text("REPLY LOST AND MORE");
    editor.pump(&laptop);
    assert!(editor.queue.idle());
    assert_eq!(
        editor.id(),
        first,
        "the rescue made before the lock is used again"
    );
    let body = laptop
        .ask(&wa_api::GetPage { id: first })
        .unwrap()
        .page
        .body;
    assert_eq!(body, "REPLY LOST AND MORE");
    assert_eq!(holding(&laptop, "REPLY LOST AND MORE"), 1);
    assert_eq!(
        holding(&laptop, "REPLY LOST"),
        1,
        "its unconfirmed text is kept"
    );
    assert_eq!(
        tagged(&laptop),
        2,
        "that rescue and the copy of what it held"
    );
}

#[test]
fn two_devices_rescue_the_same_page() {
    let cloud = Cloud::default();
    let (laptop, phone) = pair(&cloud);
    let tablet = third(&cloud);
    settle(&[&laptop, &phone, &tablet]);
    let mut a = Editor::open(&laptop);
    let mut b = Editor::open(&tablet);
    purge(&phone, demo_page_id(PAGE));
    settle(&[&phone, &laptop, &tablet]);
    a.type_text("FROM LAPTOP");
    b.type_text("FROM TABLET");
    a.pump(&laptop);
    b.pump(&tablet);
    settle(&[&laptop, &tablet, &phone]);
    for d in [&laptop, &tablet, &phone] {
        assert_eq!(holding(d, "FROM LAPTOP"), 1);
        assert_eq!(holding(d, "FROM TABLET"), 1);
        assert_eq!(tagged(d), 2);
    }
}

#[test]
fn lock_between_the_rescue_and_the_next_save() {
    let cloud = Cloud::default();
    let (laptop, phone) = pair(&cloud);
    let mut editor = Editor::open(&laptop);
    purge(&phone, demo_page_id(PAGE));
    settle(&[&phone, &laptop]);
    editor.type_text("RESCUED");
    editor.pump(&laptop);
    laptop.ask(&LockVault).unwrap();
    editor.type_text("WHILE LOCKED");
    editor.pump(&laptop);
    unlock(&laptop, PASSPHRASE).unwrap();
    editor.pump(&laptop);
    assert!(editor.queue.idle());
    assert_eq!(holding(&laptop, "WHILE LOCKED"), 1);
    assert_eq!(tagged(&laptop), 1);
}
