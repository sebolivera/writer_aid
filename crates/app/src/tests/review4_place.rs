//! Review 4: the sync place. Other formats are noticed and never touched, errors never name
//! folders, and one unreadable file never blocks the others.

use std::collections::BTreeMap;
use std::path::Path;

use wa_api::{ConnectFolder, GetPage, LockVault, SyncNow, SyncPhase};
use wa_vault::fsx;
use wa_workspace::demo_page_id;

use super::join::{save, unlock};
use super::lineage::{PAGE, settle};
use super::remote::Cloud;
use super::{Device, PASSPHRASE, files_under};
use crate::fence::Fence;

fn tree(dir: &Path) -> BTreeMap<String, Vec<u8>> {
    files_under(dir)
        .into_iter()
        .map(|(p, b)| (super::slashed(&p, dir), b))
        .collect()
}

fn connect(device: &Device, place: &Path) -> Result<wa_api::SyncStatus, wa_api::ApiError> {
    device.ask(&ConnectFolder {
        path: place.to_str().unwrap().to_owned(),
    })
}

#[test]
fn a_v3_folder_and_format_1_files_are_never_touched() {
    let place = tempfile::tempdir().unwrap();
    let p = place.path();
    fsx::write_atomic(&p.join("vault.json"), br#"{"format":1}"#).unwrap();
    fsx::write_atomic(&p.join("pages/0000000000000000000000000a.wa"), b"F1").unwrap();
    fsx::write_atomic(&p.join("v3/vault.json"), br#"{"format":3}"#).unwrap();
    fsx::write_atomic(&p.join("v3/pages/0000000000000000000000000a.wa"), b"F3").unwrap();
    if !cfg!(any(windows, target_os = "macos")) {
        let upper = p.join("V2/pages/0000000000000000000000000b.wa");
        fsx::write_atomic(&upper, b"UPPER").unwrap();
    }
    let before = tree(p);
    let (laptop, _w) = Device::created();
    let status = connect(&laptop, p).unwrap();
    assert!(status.other_versions, "the other formats are noticed");
    save(&laptop, PAGE, "v2 text");
    laptop.ask(&SyncNow).unwrap();
    let phone = Device::new(Fence::Dev);
    connect(&phone, p).unwrap();
    unlock(&phone, PASSPHRASE).unwrap();
    phone.ask(&SyncNow).unwrap();
    let id = demo_page_id(PAGE);
    assert_eq!(phone.ask(&GetPage { id }).unwrap().page.body, "v2 text");
    let after = tree(p);
    for (k, v) in &before {
        assert_eq!(after.get(k), Some(v), "{k}");
    }
    assert!(
        after
            .keys()
            .all(|k| before.contains_key(k) || k.starts_with("v2/"))
    );
}

#[test]
fn an_unversioned_dev_working_copy_is_ignored_and_kept() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path().to_path_buf();
    fsx::write_atomic(&p.join("vault/vault.json"), br#"{"format":1}"#).unwrap();
    fsx::write_atomic(&p.join("vault/pages/0000000000000000000000000a.wa"), b"OLD").unwrap();
    fsx::write_atomic(&p.join("local/device.json"), b"{}").unwrap();
    fsx::write_atomic(
        &p.join("local/remote.json"),
        br#"{"kind":"folder","folder":"/nowhere"}"#,
    )
    .unwrap();
    let before = tree(&p);
    let device = Device::on(dir, Fence::Dev);
    super::join::create(&device).unwrap();
    device.ask(&LockVault).unwrap();
    let device = device.restart(Fence::Dev);
    unlock(&device, PASSPHRASE).unwrap();
    let after = tree(device.dir.path());
    for (k, v) in &before {
        assert_eq!(after.get(k), Some(v), "{k}");
    }
}

#[test]
fn joining_while_only_the_header_reached_a_new_place() {
    for cut in 1..8 {
        let cloud = Cloud::default();
        let (laptop, _w) = Device::created();
        save(&laptop, PAGE, "WRITTEN FIRST");
        cloud.cut_after(cut);
        let _off = cloud.link(&laptop);
        cloud.heal();
        let phone = Device::new(Fence::Dev);
        if cloud.link(&phone).is_err() {
            continue;
        }
        if unlock(&phone, PASSPHRASE).is_err() {
            continue;
        }
        settle(&[&phone, &laptop, &phone, &laptop]);
        let id = demo_page_id(PAGE);
        for d in [&laptop, &phone] {
            assert_eq!(
                d.ask(&GetPage { id }).unwrap().page.body,
                "WRITTEN FIRST",
                "cut {cut}"
            );
        }
        let status = phone.ask(&SyncNow).unwrap();
        assert_eq!(status.phase, SyncPhase::Idle, "cut {cut}");
    }
}

#[cfg(unix)]
#[test]
fn errors_never_name_the_folders() {
    use std::os::unix::fs::PermissionsExt as _;
    let base = tempfile::tempdir().unwrap();
    let secret = base.path().join("Novel-By-Jane-SECRETNAME");
    let (laptop, _w) = Device::created();
    let mut shown = Vec::new();
    shown.push(format!("{:?}", connect(&laptop, &secret)));
    std::fs::create_dir_all(&secret).unwrap();
    fsx::write_atomic(&secret.join("v2/pages/0000000000000000000000000a.wa"), b"x").unwrap();
    std::fs::set_permissions(
        secret.join("v2/pages"),
        std::fs::Permissions::from_mode(0o000),
    )
    .unwrap();
    shown.push(format!("{:?}", connect(&laptop, &secret)));
    shown.push(format!("{:?}", laptop.ask(&SyncNow)));
    std::fs::set_permissions(
        secret.join("v2/pages"),
        std::fs::Permissions::from_mode(0o700),
    )
    .unwrap();
    std::fs::set_permissions(&secret, std::fs::Permissions::from_mode(0o000)).unwrap();
    shown.push(format!("{:?}", laptop.ask(&SyncNow)));
    std::fs::set_permissions(&secret, std::fs::Permissions::from_mode(0o700)).unwrap();
    for s in &shown {
        assert!(
            !s.contains("SECRETNAME") && !s.contains(base.path().to_str().unwrap()),
            "{s}"
        );
    }
}

#[cfg(unix)]
#[test]
fn one_unreadable_file_never_blocks_the_others() {
    use std::os::unix::fs::PermissionsExt as _;
    let place = tempfile::tempdir().unwrap();
    let p = place.path();
    let (laptop, _w) = Device::created();
    connect(&laptop, p).unwrap();
    laptop.ask(&SyncNow).unwrap();
    let name = "pages/0000000000000000000000000z.wa";
    let bad = p.join("v2").join(name);
    fsx::write_atomic(&bad, b"junk").unwrap();
    std::fs::set_permissions(&bad, std::fs::Permissions::from_mode(0o000)).unwrap();
    save(&laptop, PAGE, "UPLOADED ALL THE SAME");
    let rounds: Vec<_> = (0..2).map(|_| laptop.ask(&SyncNow)).collect();
    std::fs::set_permissions(&bad, std::fs::Permissions::from_mode(0o600)).unwrap();
    for status in rounds {
        let status = status.unwrap();
        assert_eq!(status.phase, SyncPhase::Idle, "{status:?}");
        assert_eq!(status.failed_files, [name], "named by its vault path only");
        assert_eq!(status.pending, 0, "everything else went up");
    }
    assert_eq!(std::fs::read(&bad).unwrap(), b"junk", "left alone");
    let phone = Device::new(Fence::Dev);
    connect(&phone, p).unwrap();
    unlock(&phone, PASSPHRASE).unwrap();
    phone.ask(&SyncNow).unwrap();
    let id = demo_page_id(PAGE);
    let body = phone.ask(&GetPage { id }).unwrap().page.body;
    assert_eq!(body, "UPLOADED ALL THE SAME");
    let fixed = laptop.ask(&SyncNow).unwrap();
    assert!(fixed.failed_files.is_empty(), "readable again: {fixed:?}");
}

#[test]
fn a_damaged_remote_file_over_a_local_one_is_named_and_cleared_once_fixed() {
    let place = tempfile::tempdir().unwrap();
    let p = place.path();
    let (laptop, _w) = Device::created();
    connect(&laptop, p).unwrap();
    laptop.ask(&SyncNow).unwrap();
    let pages = p.join("v2/pages");
    let file = std::fs::read_dir(&pages)
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .path();
    let name = format!("pages/{}", file.file_name().unwrap().to_str().unwrap());
    let good = std::fs::read(&file).unwrap();
    let local = laptop.vault_dir().join(&name);
    let mine = std::fs::read(&local).unwrap();
    for damage in [good[..good.len() / 2].to_vec(), b"garbled".to_vec()] {
        fsx::write_atomic(&file, &damage).unwrap();
        let status = laptop.ask(&SyncNow).unwrap();
        assert_eq!(
            status.failed_files,
            std::slice::from_ref(&name),
            "{status:?}"
        );
        assert_eq!(std::fs::read(&file).unwrap(), damage, "never deleted");
        assert_eq!(std::fs::read(&local).unwrap(), mine, "never installed");
    }
    fsx::write_atomic(&file, &good).unwrap();
    let fixed = laptop.ask(&SyncNow).unwrap();
    assert!(fixed.failed_files.is_empty(), "{fixed:?}");
}
