//! A re-key from this device (ADR 0020, part 3) through three apps sharing one place: the
//! others are asked to lock, the new vault goes up, the new words are confirmed, every
//! device follows, and the old folder goes only once all did.

use wa_api::{
    ApiError, ConfirmNewWords, GetNewWords, ListDevices, LockAnswer, LockOthers, LockVault,
    RekeyStep, RemoveOldVault, SessionState, StartRekey, SyncNow,
};
use wa_sync::FORMAT3_DIR;
use wa_vault::{Format, HEADER_FILE, Moved};

use super::super::Device;
use super::super::join::{body, save, unlock};
use super::super::lineage::{PAGE, count, settle};
use super::super::remote::Cloud;
use super::{NEW, relock, sync};
use crate::fence::Fence;
use crate::tests::PASSPHRASE;

/// Laptop, phone and tablet on one place, all open, each listed; the demo world's own
/// devices are left out, as they never follow.
pub(super) fn three(cloud: &Cloud) -> (Device, Device, Device) {
    let (laptop, _words) = Device::created();
    laptop.ask(&LockVault).unwrap();
    std::fs::remove_dir_all(laptop.vault_dir().join("devices")).unwrap();
    unlock(&laptop, PASSPHRASE).unwrap();
    cloud.link(&laptop).unwrap();
    let others = [Device::new(Fence::Dev), Device::new(Fence::Dev)];
    for device in &others {
        cloud.link(device).unwrap();
        unlock(device, PASSPHRASE).unwrap();
    }
    let [phone, tablet] = others;
    let page = wa_workspace::demo_page_id(PAGE);
    for device in [&laptop, &phone, &tablet] {
        device
            .ask(&wa_api::SetLastOpen { page, cursor: 0 })
            .unwrap();
    }
    settle(&[&laptop, &phone, &tablet]);
    (laptop, phone, tablet)
}

/// Starts the re-key on `device`.
pub(super) fn start(device: &Device) -> Result<wa_api::RekeyStatus, ApiError> {
    device.ask(&StartRekey {
        current: PASSPHRASE.to_owned(),
        new: NEW.to_owned(),
    })
}

/// Confirms the new words with three of them.
pub(super) fn confirm(device: &Device) {
    let words = device.ask(&GetNewWords).unwrap();
    assert_eq!(words.len(), 24);
    let pick = [2_u8, 11, 24].map(|at| (at, words[usize::from(at) - 1].clone()));
    let wrong = ConfirmNewWords {
        words: vec![(1, "zzz".to_owned()), pick[1].clone(), pick[2].clone()],
    };
    assert!(device.ask(&wrong).is_err(), "a wrong word is refused");
    let same = ConfirmNewWords {
        words: vec![pick[0].clone(), pick[0].clone(), pick[0].clone()],
    };
    assert!(device.ask(&same).is_err(), "three different positions");
    let status = device
        .ask(&ConfirmNewWords {
            words: pick.to_vec(),
        })
        .unwrap();
    assert_eq!(status.step, RekeyStep::Idle);
}

fn answers(device: &Device) -> Vec<(String, LockAnswer, Option<bool>)> {
    let list = device.ask(&ListDevices).unwrap();
    let rows = list.devices.into_iter().filter(|row| !row.this_device);
    rows.map(|row| (row.name, row.answer, row.followed))
        .collect()
}

/// `laptop` asks the others to lock; they obey, and it hears every answer.
fn lock_others(laptop: &Device, others: &[&Device]) {
    laptop.ask(&LockOthers).unwrap();
    laptop.ask(&SyncNow).unwrap();
    for device in others {
        device.ask(&SyncNow).unwrap();
        device.ask(&LockVault).unwrap();
        assert_eq!(device.state(), SessionState::Locked);
    }
    laptop.ask(&SyncNow).unwrap();
    let locked = answers(laptop);
    assert!(
        locked.iter().all(|(_n, a, _f)| *a == LockAnswer::Locked),
        "{locked:?}"
    );
}

/// A locked device meets the re-key, opens with the new passphrase and says so.
fn follow(device: &Device, cloud: &Cloud) {
    sync(device, cloud);
    assert!(
        unlock(device, PASSPHRASE).is_ok(),
        "the old one opens the copy here"
    );
    relock(device, NEW).unwrap();
    assert_eq!(device.manager.paths.active(), Format::V3, "followed");
    sync(device, cloud);
    sync(device, cloud);
}

#[test]
fn a_rekey_runs_end_to_end_and_every_device_follows() {
    let cloud = Cloud::default();
    let (laptop, phone, tablet) = three(&cloud);
    save(&phone, PAGE, "Written on the phone before the re-key.");
    lock_others(&laptop, &[&phone, &tablet]);
    let done = start(&laptop).unwrap();
    assert_eq!(done.step, RekeyStep::Words, "{done:?}");
    assert_eq!(laptop.manager.paths.active(), Format::V3);
    let stub = cloud.files()["vault.json"].clone();
    assert!(
        Moved::parse(&stub).is_some(),
        "v0.4.1 meets the stub and stops"
    );
    assert!(
        cloud
            .raw()
            .contains_key(&format!("{FORMAT3_DIR}/{HEADER_FILE}"))
    );
    confirm(&laptop);
    assert_eq!(
        body(&laptop, PAGE),
        "Written on the phone before the re-key."
    );
    for device in [&phone, &tablet] {
        follow(device, &cloud);
    }
    sync(&laptop, &cloud);
    let followed = answers(&laptop);
    assert!(
        followed.iter().all(|(_n, _a, f)| *f == Some(true)),
        "{followed:?}"
    );
    assert_eq!(
        body(&tablet, PAGE),
        "Written on the phone before the re-key."
    );
    cloud.store("vault.json", b"{}");
    assert!(
        laptop.ask(&RemoveOldVault).is_err(),
        "no stub there: nothing goes"
    );
    assert!(cloud.files().len() > 1, "the old folder is whole");
    cloud.store("vault.json", &stub);
    let removed = laptop.ask(&RemoveOldVault).unwrap();
    assert!(!removed.old_folder, "gone here");
    let left: Vec<String> = cloud.files().into_keys().collect();
    assert_eq!(left, ["vault.json"], "only the stub stays in v2/");
}

#[test]
fn going_without_an_offline_device_loses_nothing_and_keeps_the_old_folder() {
    let cloud = Cloud::default();
    let (laptop, phone, tablet) = three(&cloud);
    laptop.ask(&LockOthers).unwrap();
    laptop.ask(&SyncNow).unwrap();
    phone.ask(&SyncNow).unwrap();
    phone.ask(&LockVault).unwrap();
    laptop.ask(&SyncNow).unwrap();
    let waiting = answers(&laptop);
    assert!(
        waiting.iter().any(|(_n, a, _f)| *a == LockAnswer::Waiting),
        "{waiting:?}"
    );
    let offline = "Written on the tablet while offline.";
    save(&tablet, PAGE, offline);
    start(&laptop).unwrap();
    confirm(&laptop);
    let late = cloud
        .files()
        .into_iter()
        .find(|(path, _b)| path.starts_with("pages/"));
    let (path, mut bytes) = late.unwrap();
    bytes.push(0);
    cloud.store(&path, &bytes);
    sync(&laptop, &cloud);
    assert!(
        answers(&laptop).iter().any(|(_n, _a, f)| *f == Some(false)),
        "not followed yet"
    );
    let list = laptop.ask(&ListDevices).unwrap();
    assert_eq!(
        list.old_waiting,
        Some(1),
        "a late write waits in the old folder"
    );
    let refused = laptop.ask(&RemoveOldVault);
    assert!(
        refused.is_err(),
        "the old folder stays while a device is behind"
    );
    sync(&tablet, &cloud);
    relock(&tablet, NEW).unwrap();
    for _ in 0..3 {
        for device in [&tablet, &laptop] {
            sync(device, &cloud);
        }
    }
    assert_eq!(count(&laptop, offline), 1, "its offline line came along");
}
