//! Format 2 lives in its own folder `v2/`, in a sync place and on the device, so builds
//! of other formats never see it, and it never touches theirs (review 3).

use std::collections::BTreeMap;
use std::path::Path;

use wa_api::{ConnectFolder, SyncNow};
use wa_sync::Remote as _;
use wa_vault::fsx;

use super::join::{save, unlock};
use super::lineage::PAGE;
use super::remote::Cloud;
use super::{Device, PASSPHRASE, files_under};
use crate::fence::Fence;

/// A `vault.json` of format 1, as the build of commit 4344034 wrote it.
const FORMAT_1: &[u8] = br#"{"format":1,"vault_id":"5anananananananananananana","profile":"synthetic","created_ms":1,"key_check":"00","keyslots":[]}"#;
/// A file of that vault.
const OLD_PAGE: &str = "pages/0000000000000000000000000a.wa";

/// Every file under `dir`, by path relative to it.
fn tree(dir: &Path) -> BTreeMap<String, Vec<u8>> {
    let files = files_under(dir).into_iter().map(|(path, bytes)| {
        let inside = path.strip_prefix(dir).unwrap();
        (inside.to_str().unwrap().to_owned(), bytes)
    });
    files.collect()
}

fn connect(device: &Device, place: &Path) -> Result<wa_api::SyncStatus, wa_api::ApiError> {
    let path = place.to_str().unwrap().to_owned();
    device.ask(&ConnectFolder { path })
}

/// A place that holds a vault of format 1 and nothing else.
fn older_place() -> tempfile::TempDir {
    let place = tempfile::tempdir().unwrap();
    fsx::write_atomic(&place.path().join("vault.json"), FORMAT_1).unwrap();
    fsx::write_atomic(&place.path().join(OLD_PAGE), b"WAV1 format 1 bytes").unwrap();
    place
}

#[test]
fn format_2_lives_only_in_its_own_folder_of_the_place_and_of_the_device() {
    let place = tempfile::tempdir().unwrap();
    let (laptop, _words) = Device::created();
    connect(&laptop, place.path()).unwrap();
    save(&laptop, PAGE, "Written in format 2.");
    laptop.ask(&SyncNow).unwrap();
    let placed = tree(place.path());
    assert!(placed.contains_key("v2/vault.json"), "{:?}", placed.keys());
    assert!(
        placed.keys().all(|path| path.starts_with("v2/")),
        "{:?}",
        placed.keys()
    );
    let mine = tree(laptop.dir.path());
    assert!(
        mine.contains_key("v2/vault/vault.json"),
        "{:?}",
        mine.keys()
    );
    assert!(
        mine.keys().all(|path| path.starts_with("v2/")),
        "{:?}",
        mine.keys()
    );
}

#[test]
fn an_older_vault_in_a_place_is_neither_used_nor_touched() {
    let place = older_place();
    let before = tree(place.path());
    let (laptop, _words) = Device::created();
    let status = connect(&laptop, place.path()).unwrap();
    assert!(status.other_versions, "the writer is told");
    save(&laptop, PAGE, "Written next to an older vault.");
    laptop.ask(&SyncNow).unwrap();
    let phone = Device::new(Fence::Dev);
    connect(&phone, place.path()).unwrap();
    unlock(&phone, PASSPHRASE).unwrap();
    assert!(
        phone.ask(&SyncNow).unwrap().other_versions,
        "on every device"
    );
    let after = tree(place.path());
    for (path, bytes) in &before {
        assert!(after.get(path) == Some(bytes), "{path} untouched");
    }
}

#[test]
fn joining_a_place_with_only_an_older_vault_is_refused_plainly() {
    let place = older_place();
    let before = tree(place.path());
    let phone = Device::new(Fence::Dev);
    let refused = connect(&phone, place.path()).unwrap_err().to_string();
    assert!(refused.contains("older version"), "{refused}");
    assert!(tree(place.path()) == before, "nothing changed there");
}

#[test]
fn a_new_place_holds_vault_json_before_any_other_file() {
    for cut in 0..12 {
        let cloud = Cloud::default();
        let (laptop, _words) = Device::created();
        cloud.cut_after(cut);
        let _offline = cloud.link(&laptop);
        cloud.heal();
        let mut raw = cloud;
        let files = raw.list().unwrap_or_default();
        let header = files.iter().any(|file| file.path == "v2/vault.json");
        assert!(header || files.is_empty(), "cut {cut}: {files:?}");
    }
}
