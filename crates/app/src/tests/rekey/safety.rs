//! What a re-key must never do to a device that has not followed it: lock the writer out
//! of the copy here, leave it syncing into `v2/`, lose what reached `v2/` late, or import
//! anything twice.

use secrecy::SecretString;
use serde_json::{Value, json};
use wa_api::{GetSession, SessionState, SyncPhase};
use wa_sync::{Expect, FORMAT3_DIR, Remote as _};
use wa_vault::{Format, HEADER_FILE, KdfParams, rekey};

use super::super::Device;
use super::super::join::save;
use super::super::lineage::{PAGE, count, pair, settle};
use super::super::remote::Cloud;
use super::{NEW, UNSENT, rekey_place, relock, sync};
use crate::tests::PASSPHRASE;

/// The `vault_id` and `key_check` of a header.
fn names(header: &[u8]) -> (String, String) {
    let json: Value = serde_json::from_slice(header).unwrap();
    let text = |key: &str| json[key].as_str().unwrap().to_owned();
    (text("vault_id"), text("key_check"))
}

#[test]
fn a_forged_rekey_never_locks_the_writer_out() {
    let cloud = Cloud::default();
    let (laptop, phone) = pair(&cloud);
    settle(&[&laptop, &phone]);
    let (ours_id, ours_check) = names(&cloud.files()["vault.json"]);
    let (stranger, _words) = Device::created();
    let theirs = std::fs::read(stranger.vault_dir().join(HEADER_FILE)).unwrap();
    let (their_id, their_check) = names(&theirs);
    let staging = tempfile::tempdir().unwrap();
    let mut inner = stranger.manager.lock();
    let old = inner.session.unlocked_mut().unwrap().vault();
    let pass = SecretString::from(NEW);
    rekey(old, staging.path(), &pass, KdfParams::fast_insecure()).unwrap();
    drop(inner);
    let forged = std::fs::read_to_string(staging.path().join(HEADER_FILE)).unwrap();
    let forged = forged
        .replace(&their_id, &ours_id)
        .replace(&their_check, &ours_check);
    cloud.store_raw(&format!("{FORMAT3_DIR}/{HEADER_FILE}"), forged.as_bytes());
    let stub = json!({"format": 3, "moved": "v3", "vault_id": ours_id, "key_check": ours_check});
    cloud.store("vault.json", &serde_json::to_vec(&stub).unwrap());
    sync(&phone, &cloud);
    assert_eq!(phone.state(), SessionState::Unlocked, "never locked out");
    assert!(
        phone.ask(&GetSession).unwrap().rekeyed.is_some(),
        "it only says so"
    );
    relock(&phone, PASSPHRASE).unwrap();
    let wrong = relock(&phone, NEW).unwrap_err();
    assert!(matches!(wrong, wa_api::ApiError::BadSecret), "{wrong:?}");
    relock(&phone, PASSPHRASE).unwrap();
    assert_eq!(
        phone.manager.paths.active(),
        Format::V2,
        "still the copy here"
    );
}

#[test]
fn a_rekey_without_its_stub_still_stops_format_2_rounds() {
    let cloud = Cloud::default();
    let (laptop, phone) = pair(&cloud);
    settle(&[&laptop, &phone]);
    let switch = rekey_place(&cloud, &laptop);
    cloud.store_raw(&format!("{FORMAT3_DIR}/{HEADER_FILE}"), &switch.header);
    sync(&phone, &cloud);
    assert!(
        phone.ask(&GetSession).unwrap().rekeyed.is_some(),
        "noticed at once"
    );
    save(&phone, PAGE, UNSENT);
    let before = cloud.raw();
    let status = sync(&phone, &cloud);
    assert!(matches!(status.phase, SyncPhase::Error(_)), "{status:?}");
    assert_eq!(cloud.raw(), before, "nothing more went into v2/");
    relock(&phone, NEW).unwrap();
    for _ in 0..3 {
        sync(&phone, &cloud);
    }
    assert_eq!(count(&phone, UNSENT), 1, "the line came along");
}

#[test]
fn writes_that_reached_v2_after_the_copy_come_along() {
    let cloud = Cloud::default();
    let (laptop, phone) = pair(&cloud);
    settle(&[&laptop, &phone]);
    let switch = rekey_place(&cloud, &laptop);
    let late = "A synthetic line synced into v2/ after the re-key copied it.";
    save(&phone, PAGE, late);
    sync(&phone, &cloud);
    switch.publish(&cloud);
    for device in [&phone, &laptop] {
        sync(device, &cloud);
        relock(device, NEW).unwrap();
    }
    for _ in 0..3 {
        for device in [&laptop, &phone] {
            sync(device, &cloud);
        }
    }
    for device in [&laptop, &phone] {
        assert_eq!(count(device, late), 1, "in v3, once");
    }
}

#[test]
fn a_crash_before_the_stale_note_is_removed_imports_nothing_twice() {
    let cloud = Cloud::default();
    let (laptop, phone) = pair(&cloud);
    settle(&[&laptop, &phone]);
    cloud.cut_after(0);
    save(&phone, PAGE, UNSENT);
    cloud.heal();
    rekey_place(&cloud, &laptop).publish(&cloud);
    sync(&phone, &cloud);
    relock(&phone, NEW).unwrap();
    let note = phone.manager.paths.local().join("stale.json");
    sync(&phone, &cloud);
    let id = std::fs::read(phone.manager.paths.of(Format::V2).vault().join(HEADER_FILE));
    let (old_id, _check) = names(&id.unwrap());
    wa_vault::fsx::write_atomic(&note, &serde_json::to_vec(&old_id).unwrap()).unwrap();
    for _ in 0..3 {
        sync(&phone, &cloud);
    }
    assert_eq!(count(&phone, UNSENT), 1, "one copy");
    assert!(!note.exists(), "and the note is gone");
}

#[test]
fn the_loser_of_two_rekeys_follows_the_winner() {
    let cloud = Cloud::default();
    let (laptop, phone) = pair(&cloud);
    settle(&[&laptop, &phone]);
    let won = rekey_place(&cloud, &laptop);
    let lost = rekey_place(&cloud, &phone);
    let header = format!("{FORMAT3_DIR}/{HEADER_FILE}");
    cloud
        .clone()
        .put(&header, &won.header, &Expect::Absent)
        .unwrap();
    let refused = cloud.clone().put(&header, &lost.header, &Expect::Absent);
    assert!(refused.is_err(), "one header wins");
    cloud.store("vault.json", &won.stub);
    sync(&phone, &cloud);
    relock(&phone, NEW).unwrap();
    assert_eq!(
        phone.manager.paths.active(),
        Format::V3,
        "followed the winner"
    );
    let ours = std::fs::read(phone.manager.paths.vault().join(HEADER_FILE)).unwrap();
    assert_eq!(ours, won.header);
}
