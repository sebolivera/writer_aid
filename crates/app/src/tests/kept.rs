//! Versions set aside in `local/conflicts/` reach the writer after unlocking.

use std::fs;
use std::path::PathBuf;

use wa_api::{Binder, GetPage, GetSession, LockVault, TreeNode, UnreadableVersions};
use wa_vault::fsx;
use wa_workspace::demo_page_id;

#[cfg(unix)]
use super::editor::disk;
use super::join::{body, save, unlock};
use super::{Device, PASSPHRASE, files_under};

const PAGE: &str = "s_lamp";

/// A locked device with a version of [`PAGE`] set aside that the current one is not built
/// on; also the file and its bytes.
fn set_aside() -> (Device, PathBuf, Vec<u8>) {
    let (device, _words) = Device::created();
    let id = demo_page_id(PAGE);
    let page = device.vault_dir().join(format!("pages/{id}.wa"));
    let first = fs::read(&page).unwrap();
    save(&device, PAGE, "The version set aside.");
    let bytes = fs::read(&page).unwrap();
    device.ask(&LockVault).unwrap();
    fsx::write_atomic(&page, &first).unwrap();
    unlock(&device, PASSPHRASE).unwrap();
    save(&device, PAGE, "The current version.");
    device.ask(&LockVault).unwrap();
    let file = device.manager.paths.kept().join(format!("pages-{id}-1.wa"));
    fsx::write_atomic(&file, &bytes).unwrap();
    (device, file, bytes)
}

fn copies(device: &Device, nodes: &[TreeNode]) -> usize {
    let found = nodes.iter().map(|node| {
        let id = node.page.id;
        let text = device.ask(&GetPage { id }).unwrap().page.body;
        usize::from(text == "The version set aside.") + copies(device, &node.children)
    });
    found.sum()
}

#[test]
fn a_version_set_aside_becomes_one_visible_copy_even_after_a_crash() {
    let (device, file, bytes) = set_aside();
    unlock(&device, PASSPHRASE).unwrap();
    assert!(!file.exists(), "removed once imported");
    device.ask(&LockVault).unwrap();
    fsx::write_atomic(&file, &bytes).unwrap();
    unlock(&device, PASSPHRASE).unwrap();
    assert!(!file.exists(), "removed again");
    assert_eq!(copies(&device, &device.ask(&Binder).unwrap()), 1, "once");
    assert_eq!(body(&device, PAGE), "The current version.");
    let status = device.ask(&GetSession).unwrap();
    assert_eq!(status.state, wa_api::SessionState::Unlocked);
}

#[test]
fn an_unreadable_version_is_kept() {
    let (device, file, mut bytes) = set_aside();
    let last = bytes.len() - 1;
    bytes[last] ^= 1;
    fsx::write_atomic(&file, &bytes).unwrap();
    unlock(&device, PASSPHRASE).unwrap();
    let kept = files_under(&device.manager.paths.kept());
    assert!(kept == [(file, bytes)], "kept as it was");
    assert_eq!(device.ask(&UnreadableVersions).unwrap(), 1, "and surfaced");
}

#[cfg(unix)]
#[test]
fn a_version_that_cannot_be_imported_yet_stays_set_aside() {
    let (device, file, _bytes) = set_aside();
    disk(&device, false);
    unlock(&device, PASSPHRASE).unwrap();
    disk(&device, true);
    assert!(file.exists(), "not stored elsewhere yet");
    device.ask(&LockVault).unwrap();
    unlock(&device, PASSPHRASE).unwrap();
    assert!(!file.exists(), "imported");
    assert_eq!(copies(&device, &device.ask(&Binder).unwrap()), 1, "kept");
}
