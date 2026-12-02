//! Canary: text, passphrase and recovery words never reach any file, local or remote.

use tempfile::TempDir;
use wa_api::{Capture, ConnectFolder, LockVault, SaveBody, SyncNow, UnlockVault};

use super::{Device, PASSPHRASE, contains, files_under};
use crate::fence::Fence;

#[test]
fn no_canary_anywhere() {
    let remote = TempDir::new().unwrap();
    let (device, words) = Device::created();
    let path = remote.path().to_str().unwrap().to_owned();
    device.ask(&ConnectFolder { path }).unwrap();
    let text = "Zqxcanarytitle\nZqxcanarybody line".to_owned();
    let id = device.ask(&Capture { text }).unwrap();
    let body = "Zqxcanarysaved".to_owned();
    let base = String::new();
    device.ask(&SaveBody { id, body, base }).unwrap();
    device.ask(&SyncNow).unwrap();
    device.ask(&LockVault).unwrap();
    let device = device.restart(Fence::Dev);
    let passphrase = PASSPHRASE.to_owned();
    device.ask(&UnlockVault { passphrase }).unwrap();
    device.ask(&SyncNow).unwrap();
    let mut all = files_under(device.dir.path());
    all.extend(files_under(remote.path()));
    assert!(
        all.len() > 10,
        "the vault, its copy and local files were all checked"
    );
    let phrase = words.join(" ");
    let needles = [&b"Zqxcanary"[..], PASSPHRASE.as_bytes(), phrase.as_bytes()];
    for (file, bytes) in &all {
        for needle in needles {
            let shown = String::from_utf8_lossy(needle);
            assert!(
                !contains(bytes, needle),
                "{} holds {shown:?}",
                file.display()
            );
        }
    }
}
