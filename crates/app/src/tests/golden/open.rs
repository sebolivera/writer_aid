//! Every fixture opens, read-only and through the app, and keeps everything it holds.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use serde::Serialize;
use serde_json::Value;
use wa_api::{ApiError, ConnectFolder, RecoverVault, UnreadableVersions};
use wa_domain::{DeviceState, Id, MarkRecord, PageRecord, RelationRecord, SnapshotRecord};
use wa_vault::{ObjectKind, SecretString, Vault, fsx};

use super::super::join::{unlock, write};
use super::super::{Device, files_under};
use super::{Expected, copied, expected, fence_for, folder, root, vaults};
use crate::fence::Fence;
use crate::load::{self, Object, Read};

/// Makes `folder` read-only, or writable again. Unix only: elsewhere it does nothing and
/// the fixtures are checked unchanged afterwards instead.
#[cfg(unix)]
fn protect(folder: &Path, yes: bool) {
    use std::os::unix::fs::PermissionsExt as _;
    let mode = |bits| fs::Permissions::from_mode(bits);
    for entry in fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            protect(&path, yes);
        } else {
            fs::set_permissions(path, mode(if yes { 0o400 } else { 0o600 })).unwrap();
        }
    }
    fs::set_permissions(folder, mode(if yes { 0o500 } else { 0o700 })).unwrap();
}

#[cfg(not(unix))]
const fn protect(_folder: &Path, _yes: bool) {}

/// Checks that `vault` holds exactly the expected records, and that this version
/// understands each of them, can write it back whole, and accepts its stamp.
fn assert_records(vault: &Vault, expected: &Expected) {
    let mut found = BTreeMap::new();
    for kind in ObjectKind::SYNCED {
        for id in vault.list(kind).unwrap() {
            let object = Object { kind, id };
            let (folder, name) = object.parts();
            let plain = vault.read(kind, &Id::<()>::from_bytes(id)).unwrap();
            let record: Value = serde_json::from_slice(&plain.unwrap()).unwrap();
            let lineage = match kind {
                ObjectKind::Page => understood::<PageRecord>(vault, object),
                ObjectKind::Snapshot => understood::<SnapshotRecord>(vault, object),
                ObjectKind::Device => understood::<DeviceState>(vault, object),
                ObjectKind::Mark => understood::<MarkRecord>(vault, object),
                ObjectKind::Relation => understood::<RelationRecord>(vault, object),
                ObjectKind::Secret => None,
            };
            let lineage = lineage.unwrap();
            assert!(lineage.next().is_some(), "{folder}/{name}: a sound stamp");
            found.insert(format!("{folder}/{name}"), record);
        }
    }
    assert_eq!(found, expected.records, "every record, exactly");
}

fn understood<T>(vault: &Vault, object: Object) -> Option<wa_sync::lineage::Lineage>
where
    T: serde::de::DeserializeOwned + Serialize,
{
    match load::read::<T>(vault, object) {
        Read::Found((_record, lineage)) => Some(lineage),
        Read::Absent | Read::Newer | Read::Unreadable => None,
    }
}

#[test]
fn every_fixture_opens_read_only_with_each_passphrase_and_says_exactly_what_it_did() {
    for name in vaults() {
        let expected = expected(&name);
        let place = folder(&name);
        let before = files_under(&place);
        let scratch = tempfile::tempdir().unwrap();
        let copy = scratch.path().join("v2");
        for (path, bytes) in &before {
            fsx::write_atomic(&copy.join(path.strip_prefix(&place).unwrap()), bytes).unwrap();
        }
        protect(&copy, true);
        assert_eq!(
            expected.test_only_passphrases.len(),
            2,
            "{name}: two keyslots"
        );
        for passphrase in &expected.test_only_passphrases {
            let vault = Vault::unlock(&copy, &SecretString::from(passphrase.clone())).unwrap();
            assert_records(&vault, &expected);
            let sealed = fs::read(root().join(&name).join("secret.sealed")).unwrap();
            let secret = vault.open(&sealed).unwrap();
            assert_eq!(secret.as_slice(), expected.secret.as_bytes(), "{name}");
        }
        assert!(files_under(&place) == before, "{name}: nothing written");
        protect(&copy, false);
    }
}

#[test]
fn every_fixture_opens_with_its_words_and_keeps_everything_through_an_edit() {
    for name in vaults() {
        let expected = expected(&name);
        let device = copied(&name, fence_for(&name));
        let new_passphrase = "a new synthetic passphrase".to_owned();
        let phrase = expected.test_only_recovery_words.clone();
        let call = RecoverVault {
            phrase,
            new_passphrase: new_passphrase.clone(),
        };
        device.ask(&call).unwrap();
        assert_eq!(device.ask(&UnreadableVersions).unwrap(), 0, "{name}");
        write(&device, expected.edit, "Edited by this version.");
        device.ask(&wa_api::LockVault).unwrap();
        unlock(&device, &new_passphrase).unwrap();
        let mut inner = device.manager.lock();
        let vault = inner.session.unlocked_mut().unwrap().vault();
        let plain = vault.read(ObjectKind::Page, &expected.edit).unwrap();
        let mut now: Value = serde_json::from_slice(&plain.unwrap()).unwrap();
        let path = format!("pages/{}.wa", expected.edit);
        let mut then = expected.records[&path].clone();
        assert_eq!(now["body"], "Edited by this version.", "{name}");
        for record in [&mut now, &mut then] {
            let fields = record.as_object_mut().unwrap();
            fields.remove("body");
            fields["lineage"].as_object_mut().unwrap().remove("dots");
            fields["lineage"].as_object_mut().unwrap().remove("of");
            fields["meta"].as_object_mut().unwrap().remove("updated");
        }
        assert_eq!(now, then, "{name}: nothing else changed");
    }
}

#[test]
fn every_fixture_can_be_joined_from_a_place_and_stays_as_it_was_there() {
    for name in vaults() {
        let expected = expected(&name);
        let fence = fence_for(&name);
        let place = tempfile::tempdir().unwrap();
        for (path, bytes) in files_under(&root().join(&name)) {
            let inside = path.strip_prefix(root().join(&name)).unwrap();
            fsx::write_atomic(&place.path().join(inside), &bytes).unwrap();
        }
        let before = files_under(place.path());
        let device = Device::new(fence);
        let folder = place.path().to_str().unwrap().to_owned();
        device.ask(&ConnectFolder { path: folder }).unwrap();
        unlock(&device, &expected.test_only_passphrases[1]).unwrap();
        assert_eq!(device.ask(&UnreadableVersions).unwrap(), 0, "{name}");
        let after: BTreeMap<_, _> = files_under(place.path()).into_iter().collect();
        for (path, bytes) in before {
            assert!(
                after.get(&path) == Some(&bytes),
                "{name}: {} kept",
                path.display()
            );
        }
    }
}

#[test]
fn a_development_build_never_opens_the_real_fixture() {
    let device = copied("format-2-real", Fence::Dev);
    let expected = expected("format-2-real");
    let opened = unlock(&device, &expected.test_only_passphrases[0]);
    assert!(
        matches!(opened, Err(ApiError::Unsupported(_))),
        "{opened:?}"
    );
}
