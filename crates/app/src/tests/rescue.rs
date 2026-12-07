//! Typing on a page purged on another device: the text is stored at once, in one new page
//! tagged `conflict`, and the editor moves there (review 3).

use serde_json::Value;
use wa_api::{LockVault, PurgePage, SyncNow, TrashPage};
use wa_domain::{Id, PageId};
use wa_vault::ObjectKind;
use wa_workspace::demo_page_id;

use super::editor::Editor;
#[cfg(unix)]
use super::editor::disk;
use super::join::unlock;
use super::lineage::{PAGE, pair, settle};
use super::remote::Cloud;
use super::{Device, PASSPHRASE};
use crate::fence::Fence;

/// Every live page record on disk.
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

/// The pages on disk tagged `conflict` whose text or synopsis is `wanted`.
fn rescued(device: &Device, wanted: &str) -> usize {
    let tagged = |record: &Value| {
        let tags = record["meta"]["tags"]
            .as_array()
            .cloned()
            .unwrap_or_default();
        tags.iter().any(|tag| tag == "conflict")
    };
    let holds = |record: &Value| record["body"] == wanted || record["meta"]["synopsis"] == wanted;
    let found = records(device)
        .into_iter()
        .filter(|r| tagged(r) && holds(r));
    found.count()
}

/// Pages tagged `conflict` on disk.
fn tagged(device: &Device) -> usize {
    let found = records(device).into_iter().filter(|record| {
        let tags = record["meta"]["tags"]
            .as_array()
            .cloned()
            .unwrap_or_default();
        tags.iter().any(|tag| tag == "conflict")
    });
    found.count()
}

/// A laptop showing the page, which the phone purged; the laptop already synced that.
fn purged_elsewhere(cloud: &Cloud) -> (Device, Device, Editor) {
    let (laptop, phone) = pair(cloud);
    let editor = Editor::open(&laptop);
    let id = demo_page_id(PAGE);
    phone.ask(&TrashPage { id }).unwrap();
    phone.ask(&PurgePage { id }).unwrap();
    settle(&[&phone, &laptop]);
    (laptop, phone, editor)
}

#[test]
fn r3_typing_on_a_page_purged_elsewhere_becomes_durable() {
    let cloud = Cloud::default();
    let (laptop, phone, mut editor) = purged_elsewhere(&cloud);
    editor.type_text("TYPED AFTER THE PURGE ARRIVED");
    editor.pump(&laptop);
    assert_eq!(
        rescued(&laptop, "TYPED AFTER THE PURGE ARRIVED"),
        1,
        "on disk at once"
    );
    assert!(!editor.queue.waiting(), "nothing waits in RAM only");
    for text in ["more", "more typing", "more typing still"] {
        editor.type_text(text);
        editor.pump(&laptop);
    }
    assert_eq!(rescued(&laptop, "more typing still"), 1, "the same page");
    assert_eq!(
        tagged(&laptop),
        1,
        "exactly one page, never one per keystroke"
    );
    settle(&[&laptop, &phone]);
    assert_eq!(rescued(&phone, "more typing still"), 1, "and it syncs");
}

#[test]
fn details_typed_on_a_page_purged_elsewhere_are_kept_too() {
    let cloud = Cloud::default();
    let (laptop, phone, mut editor) = purged_elsewhere(&cloud);
    editor.type_synopsis("A SYNOPSIS TYPED AFTER THE PURGE");
    editor.pump(&laptop);
    assert_eq!(
        rescued(&laptop, "A SYNOPSIS TYPED AFTER THE PURGE"),
        1,
        "kept at once"
    );
    editor.type_text("AND TEXT");
    editor.pump(&laptop);
    assert_eq!(tagged(&laptop), 1, "one page for both");
    settle(&[&laptop, &phone]);
    assert_eq!(rescued(&phone, "AND TEXT"), 1, "synced");
}

#[cfg(unix)]
#[test]
fn retries_and_typing_during_the_rescue_make_exactly_one_page() {
    let cloud = Cloud::default();
    let (laptop, _phone, mut editor) = purged_elsewhere(&cloud);
    editor.type_text("FIRST");
    disk(&laptop, false);
    editor.pump(&laptop);
    editor.pump(&laptop);
    disk(&laptop, true);
    assert!(editor.queue.waiting(), "the disk refused it");
    editor.type_text("SECOND");
    let job = editor.queue.take().unwrap();
    editor.type_text("TYPED WHILE THE RESCUE WAS ON ITS WAY");
    editor.send(&laptop, &job);
    editor.pump(&laptop);
    let last = "TYPED WHILE THE RESCUE WAS ON ITS WAY";
    assert_eq!(rescued(&laptop, last), 1, "the newest text");
    assert_eq!(tagged(&laptop), 1, "one page");
    assert!(editor.queue.idle(), "all saved");
}

#[test]
fn a_lock_before_the_save_still_rescues_once_after_the_unlock() {
    let cloud = Cloud::default();
    let (laptop, _phone, mut editor) = purged_elsewhere(&cloud);
    editor.type_text("TYPED BEFORE THE LOCK");
    laptop.ask(&LockVault).unwrap();
    editor.pump(&laptop);
    assert!(editor.queue.waiting(), "locked");
    unlock(&laptop, PASSPHRASE).unwrap();
    editor.pump(&laptop);
    editor.type_text("TYPED AFTER THE UNLOCK");
    editor.pump(&laptop);
    laptop.ask(&LockVault).unwrap();
    unlock(&laptop, PASSPHRASE).unwrap();
    editor.type_text("TYPED AFTER ANOTHER UNLOCK");
    editor.pump(&laptop);
    assert_eq!(rescued(&laptop, "TYPED AFTER ANOTHER UNLOCK"), 1, "kept");
    assert_eq!(tagged(&laptop), 1, "in one page");
}

#[test]
fn a_rescue_survives_a_restart_before_the_next_sync() {
    let cloud = Cloud::default();
    let (laptop, phone, mut editor) = purged_elsewhere(&cloud);
    editor.type_text("RESCUED, THEN THE APP STOPPED");
    editor.pump(&laptop);
    let laptop = laptop.restart(Fence::Dev);
    unlock(&laptop, PASSPHRASE).unwrap();
    laptop.manager.lock().live = Some(Box::new(cloud));
    laptop.ask(&SyncNow).unwrap();
    settle(&[&laptop, &phone]);
    for device in [&laptop, &phone] {
        assert_eq!(rescued(device, "RESCUED, THEN THE APP STOPPED"), 1, "kept");
    }
}

#[test]
fn a_save_to_a_page_never_known_here_is_kept_as_well() {
    let (laptop, _words) = Device::created();
    let id = PageId::from_bytes([7; 16]);
    let call = wa_api::SaveBody {
        id,
        body: "FOR A PAGE THIS DEVICE NEVER HAD".to_owned(),
        base: String::new(),
    };
    let saved = laptop.ask(&call).unwrap();
    let again = laptop.ask(&call).unwrap();
    assert_eq!(
        rescued(&laptop, "FOR A PAGE THIS DEVICE NEVER HAD"),
        1,
        "one page"
    );
    assert_eq!(saved, again, "a retry adds nothing");
}
