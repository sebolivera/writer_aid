//! Records and vaults of other versions of the app are never changed (ADR 0014).

use std::fs;

use serde_json::{Value, json};
use wa_api::{
    ApiError, ConnectFolder, CreateVault, GetPage, LockVault, RecoverVault, SaveBody, SetBridge,
    SyncNow, SyncPhase, TrashPage, UnreadableVersions,
};
use wa_domain::Id;
use wa_vault::{HEADER_FILE, ObjectKind, fsx};
use wa_workspace::demo_page_id;

use super::join::{save, unlock, write};
use super::lineage::{PAGE, pair, settle};
use super::remote::Cloud;
use super::{Device, PASSPHRASE, files_under};
use crate::fence::Fence;

/// Changes a record of an open vault as a newer app would, and answers its file's bytes.
fn rewrite(
    device: &Device,
    kind: ObjectKind,
    id: [u8; 16],
    change: impl Fn(&mut Value),
) -> Vec<u8> {
    let id = Id::<()>::from_bytes(id);
    let mut inner = device.manager.lock();
    let vault = inner.session.unlocked_mut().unwrap().vault();
    let plain = vault.read(kind, &id).unwrap().unwrap();
    let mut record: Value = serde_json::from_slice(&plain).unwrap();
    change(&mut record);
    vault
        .write(kind, &id, &serde_json::to_vec(&record).unwrap())
        .unwrap();
    bytes(device, kind, id)
}

fn bytes(device: &Device, kind: ObjectKind, id: Id<()>) -> Vec<u8> {
    let folder = device.vault_dir().join(kind.folder().unwrap());
    fs::read(folder.join(format!("{id}.wa"))).unwrap()
}

fn reopen(device: &Device) {
    device.ask(&LockVault).unwrap();
    unlock(device, PASSPHRASE).unwrap();
}

#[test]
fn a_page_this_version_cannot_write_back_is_counted_and_never_changed() {
    let page = *demo_page_id(PAGE).as_bytes();
    let changes: [fn(&mut Value); 3] = [
        |record| record["meta"]["status"] = json!("polished"),
        |record| record["state"] = json!("archived"),
        |record| record["meta"]["fields"]["x"] = json!({"type": "text", "value": "", "unit": 1}),
    ];
    for change in changes {
        let (device, _words) = Device::created();
        let before = rewrite(&device, ObjectKind::Page, page, change);
        reopen(&device);
        assert_eq!(device.ask(&UnreadableVersions).unwrap(), 1, "counted");
        let id = demo_page_id(PAGE);
        let (body, base) = ("over it".to_owned(), String::new());
        let saved = device.ask(&SaveBody { id, body, base }).unwrap();
        assert!(
            saved.moved_to.is_some_and(|to| to != id),
            "kept in a new page"
        );
        assert!(device.ask(&TrashPage { id }).is_err(), "refused");
        let after = bytes(&device, ObjectKind::Page, Id::from_bytes(page));
        assert!(after == before, "the same bytes");
    }
}

#[test]
fn additions_at_any_level_survive_an_edit() {
    let (device, _words) = Device::created();
    let id = demo_page_id(PAGE);
    rewrite(&device, ObjectKind::Page, *id.as_bytes(), |record| {
        record["later"] = json!({"deep": [1]});
        record["meta"]["later"] = json!({"deep": [2]});
    });
    reopen(&device);
    write(&device, id, "An edit by this version.");
    let mut inner = device.manager.lock();
    let vault = inner.session.unlocked_mut().unwrap().vault();
    let plain = vault.read(ObjectKind::Page, &id).unwrap().unwrap();
    let record: Value = serde_json::from_slice(&plain).unwrap();
    assert_eq!(record["body"], "An edit by this version.");
    assert_eq!(record["later"], json!({"deep": [1]}));
    assert_eq!(record["meta"]["later"], json!({"deep": [2]}));
}

#[test]
fn this_devices_own_state_is_never_replaced_if_it_cannot_be_read() {
    let (device, _words) = Device::created();
    let note = || SetBridge {
        text: "Next.".to_owned(),
        page: None,
    };
    device.ask(&note()).unwrap();
    let me = *device.manager.lock().device.id.as_bytes();
    let before = rewrite(&device, ObjectKind::Device, me, |record| {
        record["days"] = json!("in another form");
    });
    reopen(&device);
    assert!(device.ask(&note()).is_err(), "refused");
    save(&device, PAGE, "Text is still saved.");
    let after = bytes(&device, ObjectKind::Device, Id::from_bytes(me));
    assert!(after == before, "the same bytes");
}

#[test]
fn newer_records_sync_as_they_are_and_wait_where_both_sides_differ() {
    let cloud = Cloud::default();
    let (laptop, phone) = pair(&cloud);
    let page = *demo_page_id(PAGE).as_bytes();
    let newer = rewrite(&laptop, ObjectKind::Page, page, |record| {
        record["state"] = json!("archived");
    });
    settle(&[&laptop, &phone]);
    let old = phone.ask(&GetPage {
        id: demo_page_id(PAGE),
    });
    assert!(old.is_ok(), "the phone still shows its version");
    save(&phone, PAGE, "Edited on the phone.");
    settle(&[&phone, &laptop]);
    let here = bytes(&laptop, ObjectKind::Page, Id::from_bytes(page));
    assert!(here == newer, "untouched on the laptop");
    assert_eq!(super::join::body(&phone, PAGE), "Edited on the phone.");
    let tablet = Device::new(Fence::Dev);
    cloud.store(&format!("pages/{}.wa", demo_page_id(PAGE)), &newer);
    cloud.link(&tablet).unwrap();
    unlock(&tablet, PASSPHRASE).unwrap();
    let there = bytes(&tablet, ObjectKind::Page, Id::from_bytes(page));
    assert!(there == newer, "a new device gets the same bytes");
    assert_eq!(tablet.ask(&UnreadableVersions).unwrap(), 1, "counted");
}

fn refused(result: Result<impl Sized, ApiError>, why: &str) {
    match result {
        Err(ApiError::Unsupported(reason)) => assert!(reason.contains(why), "{reason}"),
        Err(other) => panic!("not a clear refusal: {other:?}"),
        Ok(_) => panic!("not refused"),
    }
}

#[test]
fn a_vault_of_another_format_is_refused_unchanged() {
    for (format, why) in [(1, "old test version"), (3, "newer version")] {
        let (device, phrase) = Device::created();
        device.ask(&LockVault).unwrap();
        let file = device.vault_dir().join(HEADER_FILE);
        let header = fs::read_to_string(&file).unwrap();
        let header = header.replace("\"format\": 2", &format!("\"format\": {format}"));
        fsx::write_atomic(&file, header.as_bytes()).unwrap();
        let device = device.restart(Fence::Dev);
        let before = files_under(device.dir.path());
        refused(unlock(&device, PASSPHRASE), why);
        let new_passphrase = PASSPHRASE.to_owned();
        refused(
            device.ask(&RecoverVault {
                phrase,
                new_passphrase,
            }),
            why,
        );
        let place = tempfile::tempdir().unwrap();
        let path = place.path().to_str().unwrap().to_owned();
        refused(device.ask(&ConnectFolder { path }), why);
        let passphrase = PASSPHRASE.to_owned();
        assert!(device.ask(&CreateVault { passphrase }).is_err(), "refused");
        assert!(files_under(device.dir.path()) == before, "nothing changed");
        assert!(files_under(place.path()).is_empty(), "nothing sent");
    }
}

#[test]
fn a_place_holding_another_format_is_refused_unchanged() {
    for joining in [false, true] {
        for format in [1, 3] {
            let (other, _words) = Device::created();
            let header = fs::read_to_string(other.vault_dir().join(HEADER_FILE)).unwrap();
            let header = header.replace("\"format\": 2", &format!("\"format\": {format}"));
            let place = tempfile::tempdir().unwrap();
            let inside = place.path().join(wa_sync::FORMAT_DIR);
            fsx::write_atomic(&inside.join(HEADER_FILE), header.as_bytes()).unwrap();
            let device = if joining {
                Device::new(Fence::Dev)
            } else {
                Device::created().0
            };
            let (here, there) = (files_under(device.dir.path()), files_under(place.path()));
            let path = place.path().to_str().unwrap().to_owned();
            refused(
                device.ask(&ConnectFolder { path }),
                "another version of the app",
            );
            assert!(files_under(device.dir.path()) == here, "nothing changed");
            assert!(files_under(place.path()) == there, "nothing sent");
        }
    }
}

#[test]
fn files_of_another_format_stop_the_round() {
    for magic in *b"13" {
        let cloud = Cloud::default();
        let (laptop, _words) = Device::created();
        cloud.link(&laptop).unwrap();
        let (_path, mut sealed) = cloud
            .files()
            .into_iter()
            .find(|(path, _)| path.starts_with("pages/"))
            .unwrap();
        sealed[3] = magic;
        let added = format!("pages/{}.wa", Id::<()>::from_bytes([1; 16]));
        cloud.store(&added, &sealed);
        let status = laptop.ask(&SyncNow).unwrap();
        assert!(matches!(status.phase, SyncPhase::Error(_)), "{status:?}");
        assert!(!laptop.vault_dir().join(&added).exists(), "not taken in");
        assert!(cloud.files()[&added] == sealed, "left alone");
    }
}
