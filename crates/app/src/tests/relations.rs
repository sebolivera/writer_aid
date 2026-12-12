//! Relationships between pages sync like pages (ADR 0018): edits on two devices keep both
//! versions, a removal reaches every device, and a purged page takes its relationships
//! with it, through markers, never deletions.

use serde_json::Value;
use wa_api::{ListRelations, PurgePage, RelationRow, RemoveRelation, SaveRelation, SyncNow};
use wa_domain::{Id, PageId};
use wa_vault::ObjectKind;
use wa_workspace::demo_page_id;

use super::join::unlock;
use super::remote::Cloud;
use super::{Device, PASSPHRASE};
use crate::fence::Fence;

/// The laptop made the demo vault (with its relationships); the phone joined it.
fn pair(cloud: &Cloud) -> (Device, Device) {
    let (laptop, _words) = Device::created();
    cloud.link(&laptop).unwrap();
    let phone = Device::new(Fence::Dev);
    cloud.link(&phone).unwrap();
    unlock(&phone, PASSPHRASE).unwrap();
    (laptop, phone)
}

fn rounds(devices: &[&Device]) -> u32 {
    let mut most = 0;
    for _ in 0..2 {
        for device in devices {
            most = most.max(device.ask(&SyncNow).unwrap().conflicts);
        }
    }
    most
}

fn listed(device: &Device, key: &str) -> Vec<RelationRow> {
    let page = demo_page_id(key);
    device.ask(&ListRelations { page }).unwrap()
}

/// Maren's relationship to Iris, as `device` shows it on Iris's page.
fn mentor(device: &Device) -> RelationRow {
    let rows = listed(device, "iris");
    let maren = demo_page_id("maren");
    rows.into_iter().find(|row| row.other == maren).unwrap()
}

fn relabel(device: &Device, row: &RelationRow, label: &str) {
    let mut draft = row.draft.clone();
    label.clone_into(&mut draft.label);
    let call = SaveRelation {
        id: Some(row.id),
        base: Some(row.draft.clone()),
        draft,
    };
    device.ask(&call).unwrap();
}

/// Every relationship file on `device`, decrypted.
fn files(device: &Device) -> Vec<Value> {
    let mut inner = device.manager.lock();
    let vault = inner.session.unlocked_mut().unwrap().vault();
    let ids = vault.list(ObjectKind::Relation).unwrap();
    let plain = ids.into_iter().map(|raw| {
        let read = vault.read(ObjectKind::Relation, &Id::<()>::from_bytes(raw));
        serde_json::from_slice(&read.unwrap().unwrap()).unwrap()
    });
    plain.collect()
}

#[test]
fn relationships_reach_the_other_device_in_their_own_folder() {
    let cloud = Cloud::default();
    let (laptop, phone) = pair(&cloud);
    assert_eq!(rounds(&[&laptop, &phone]), 0);
    assert_eq!(mentor(&phone).role, "mentor of", "Maren is Iris's mentor");
    let remote = cloud.files();
    let held = remote.keys().filter(|path| path.starts_with("relations/"));
    assert_eq!(held.count(), files(&laptop).len(), "one file each");
}

#[test]
fn two_devices_changing_one_relationship_keep_both_versions() {
    let cloud = Cloud::default();
    let (laptop, phone) = pair(&cloud);
    assert_eq!(rounds(&[&laptop, &phone]), 0);
    relabel(&laptop, &mentor(&laptop), "guardian of");
    relabel(&phone, &mentor(&phone), "teacher of");
    assert_eq!(
        rounds(&[&laptop, &phone, &laptop]),
        1,
        "the copy counts as a conflict"
    );
    for device in [&laptop, &phone] {
        let maren = demo_page_id("maren");
        let rows = listed(device, "iris")
            .into_iter()
            .filter(|row| row.other == maren);
        let mut roles: Vec<(String, bool)> = rows.map(|row| (row.role, row.conflict)).collect();
        roles.sort();
        let [(first, one), (second, two)] = roles.try_into().unwrap();
        assert_eq!(
            [first.as_str(), second.as_str()],
            ["guardian of", "teacher of"],
            "no loss"
        );
        assert!(one != two, "one of them is the flagged copy");
    }
    assert_eq!(files(&laptop), files(&phone), "both devices agree");
}

#[test]
fn a_removal_wins_and_an_edit_made_meanwhile_is_kept_as_a_copy() {
    let cloud = Cloud::default();
    let (laptop, phone) = pair(&cloud);
    assert_eq!(rounds(&[&laptop, &phone]), 0);
    let row = mentor(&laptop);
    laptop.ask(&RemoveRelation { id: row.id }).unwrap();
    relabel(&phone, &mentor(&phone), "teacher of");
    rounds(&[&laptop, &phone, &laptop]);
    for device in [&laptop, &phone] {
        let kept = mentor(device);
        assert!(kept.id != row.id && kept.conflict, "a flagged copy");
        assert_eq!(kept.role, "teacher of", "holds the edit");
    }
    let gone = files(&laptop)
        .into_iter()
        .find(|it| it["id"] == row.id.to_string());
    assert_eq!(gone.unwrap()["state"], "gone", "the marker stays");
}

#[test]
fn a_purged_page_takes_its_relationships_off_every_device_and_the_remote() {
    let cloud = Cloud::default();
    let (laptop, phone) = pair(&cloud);
    assert_eq!(rounds(&[&laptop, &phone]), 0);
    let maren: PageId = demo_page_id("maren");
    let before = files(&phone).len();
    laptop.ask(&wa_api::TrashPage { id: maren }).unwrap();
    laptop.ask(&PurgePage { id: maren }).unwrap();
    let late = SaveRelation {
        id: None,
        base: None,
        draft: wa_api::RelationDraft {
            from: Some(maren),
            to: Some(demo_page_id("corvin")),
            label: "aunt of".to_owned(),
            back: "nephew of".to_owned(),
            ..wa_api::RelationDraft::default()
        },
    };
    phone.ask(&late).unwrap();
    rounds(&[&laptop, &phone, &laptop]);
    for device in [&laptop, &phone] {
        assert!(
            listed(device, "iris").iter().all(|row| row.other != maren),
            "gone"
        );
        assert!(
            listed(device, "corvin")
                .iter()
                .all(|row| row.other != maren),
            "late one too"
        );
        let all = files(device);
        assert_eq!(all.len(), before + 1, "markers, no file deleted");
        for record in all.iter().filter(|it| it["state"] == "gone") {
            let keys = record.as_object().unwrap().keys().map(String::as_str);
            let mut keys: Vec<&str> = keys.collect();
            keys.sort_unstable();
            assert_eq!(keys, ["deleted", "id", "lineage", "state"], "no writing");
        }
    }
}

#[test]
fn an_edit_made_while_its_page_was_purged_is_kept_visible_on_every_device() {
    let cloud = Cloud::default();
    let (laptop, phone) = pair(&cloud);
    assert_eq!(rounds(&[&laptop, &phone]), 0);
    let maren: PageId = demo_page_id("maren");
    laptop.ask(&wa_api::TrashPage { id: maren }).unwrap();
    laptop.ask(&PurgePage { id: maren }).unwrap();
    relabel(&phone, &mentor(&phone), "teacher of");
    rounds(&[&laptop, &phone, &laptop, &phone]);
    for device in [&laptop, &phone] {
        let kept = mentor(device);
        assert!(
            kept.conflict && kept.title.is_empty(),
            "a flagged copy, Maren gone"
        );
        assert_eq!(kept.role, "teacher of", "the edit is not lost");
    }
}
