//! Second, independent tests for rules that only one test guarded (review 3 mutations N3,
//! N4, N6; N7 is in `wa-workspace`), through the whole app, and the reviewer's scenarios
//! that passed.

use serde_json::Value;
use wa_api::{
    Capture, EditableMeta, FileCapture, FileMode, GetPage, ListSnapshots, RestoreSnapshot,
    SaveBody, SaveMeta, SyncNow, TakeSnapshot,
};
use wa_domain::Id;
use wa_vault::ObjectKind;
use wa_workspace::demo_page_id;

use super::copies::texts;
use super::editor::Editor;
use super::join::{body, save};
use super::lineage::{PAGE, count, pair, settle};
use super::remote::Cloud;

/// The tags of every page on disk.
fn all_tags(device: &super::Device) -> Vec<String> {
    let mut inner = device.manager.lock();
    let vault = inner.session.unlocked_mut().unwrap().vault();
    let mut tags = Vec::new();
    for raw in vault.list(ObjectKind::Page).unwrap() {
        let plain = vault.read(ObjectKind::Page, &Id::<()>::from_bytes(raw));
        let record: Value = serde_json::from_slice(&plain.unwrap().unwrap()).unwrap();
        tags.push(record["meta"]["tags"].to_string());
    }
    tags
}

#[test]
fn n3_tags_changed_on_both_sides_keep_theirs_in_a_copy() {
    let cloud = Cloud::default();
    let (laptop, phone) = pair(&cloud);
    let id = demo_page_id(PAGE);
    let mut editor = Editor::open(&laptop);
    let base = editor.form.clone();
    let mut theirs = base.clone();
    theirs.tags = vec!["from-phone".to_owned()];
    phone
        .ask(&SaveMeta {
            id,
            meta: theirs,
            base,
        })
        .unwrap();
    settle(&[&phone, &laptop]);
    editor.form.tags = vec!["from-laptop".to_owned()];
    editor.queue.meta(id, editor.form.clone());
    editor.pump(&laptop);
    settle(&[&laptop, &phone]);
    for device in [&laptop, &phone] {
        let tags = all_tags(device);
        assert!(tags.iter().any(|t| t.contains("from-phone")), "theirs kept");
        assert!(tags.iter().any(|t| t.contains("from-laptop")), "ours kept");
    }
}

#[test]
fn n4_a_save_with_an_empty_base_keeps_the_text_it_replaces() {
    let cloud = Cloud::default();
    let (laptop, phone) = pair(&cloud);
    save(&laptop, PAGE, "TEXT ALREADY THERE");
    let id = demo_page_id(PAGE);
    let call = SaveBody {
        id,
        body: "SAVED WITHOUT A BASE".to_owned(),
        base: String::new(),
    };
    laptop.ask(&call).unwrap();
    settle(&[&laptop, &phone]);
    for device in [&laptop, &phone] {
        assert_eq!(count(device, "TEXT ALREADY THERE"), 1, "kept as a copy");
        assert_eq!(body(device, PAGE), "SAVED WITHOUT A BASE");
    }
}

#[test]
fn n4_details_with_an_empty_base_never_wipe_a_value() {
    let cloud = Cloud::default();
    let (laptop, phone) = pair(&cloud);
    let id = demo_page_id(PAGE);
    let page = laptop.ask(&GetPage { id }).unwrap().page;
    let mut meta = EditableMeta::of(&page.meta);
    meta.synopsis = "NEW SYNOPSIS".to_owned();
    let base = EditableMeta::default();
    laptop.ask(&SaveMeta { id, meta, base }).unwrap();
    settle(&[&laptop, &phone]);
    let after = phone.ask(&GetPage { id }).unwrap().page;
    assert_eq!(
        (after.meta.title, after.meta.fields),
        (page.meta.title, page.meta.fields)
    );
}

#[test]
fn n6_a_restore_keeps_the_present_text_in_a_snapshot_on_every_device() {
    let cloud = Cloud::default();
    let (laptop, phone) = pair(&cloud);
    let id = demo_page_id(PAGE);
    save(&laptop, PAGE, "THE SNAPSHOT");
    laptop
        .ask(&TakeSnapshot {
            id,
            label: "s".to_owned(),
        })
        .unwrap();
    save(&laptop, PAGE, "THE PRESENT");
    let snapshot = laptop.ask(&ListSnapshots { id }).unwrap()[0].id;
    laptop.ask(&RestoreSnapshot { snapshot }).unwrap();
    settle(&[&laptop, &phone]);
    assert_eq!(body(&phone, PAGE), "THE SNAPSHOT", "restored");
    let mut inner = phone.manager.lock();
    let vault = inner.session.unlocked_mut().unwrap().vault();
    let kept = vault
        .list(ObjectKind::Snapshot)
        .unwrap()
        .into_iter()
        .any(|raw| {
            let plain = vault.read(ObjectKind::Snapshot, &Id::<()>::from_bytes(raw));
            let record: Value = serde_json::from_slice(&plain.unwrap().unwrap()).unwrap();
            record["body"] == "THE PRESENT"
        });
    assert!(kept, "the present text is in a snapshot");
}

#[test]
fn an_inbox_append_during_typing_keeps_both() {
    let cloud = Cloud::default();
    let (laptop, phone) = pair(&cloud);
    let mut editor = Editor::open(&laptop);
    editor.type_text("MINE UNSAVED");
    let capture = laptop
        .ask(&Capture {
            text: "CAPTURED LINE".to_owned(),
        })
        .unwrap();
    let target = demo_page_id(PAGE);
    laptop
        .ask(&FileCapture {
            capture,
            target,
            mode: FileMode::Append,
        })
        .unwrap();
    editor.pump(&laptop);
    laptop.ask(&SyncNow).unwrap();
    settle(&[&laptop, &phone]);
    for device in [&laptop, &phone] {
        let all = texts(device);
        assert!(all.iter().any(|t| t.contains("MINE UNSAVED")), "mine");
        assert!(
            all.iter().any(|t| t.contains("CAPTURED LINE")),
            "the capture"
        );
    }
}
