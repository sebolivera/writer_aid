//! Forgetting the vault on this device: temporary folders only, the sync place untouched.

use tempfile::TempDir;
use wa_api::{
    ApiError, CheckForget, ConnectFolder, ForgetCheck, ForgetVault, GetSettings, RemoteKind,
    SessionState, SetSettings, Theme,
};
use wa_workspace::demo_page_id;

use super::join::write;
use super::{Device, files_under};
use crate::fence::Fence;

fn connect(device: &Device, remote: &TempDir) {
    let path = remote.path().to_str().unwrap().to_owned();
    device.ask(&ConnectFolder { path }).unwrap();
}

fn forget(device: &Device, confirm: &str, lose_unsynced: bool) -> Result<SessionState, ApiError> {
    let call = ForgetVault {
        confirm: confirm.to_owned(),
        lose_unsynced,
    };
    device.ask(&call).map(|status| status.state)
}

#[test]
fn a_synced_vault_is_forgotten_here_and_stays_in_the_sync_place() {
    let remote = tempfile::tempdir().unwrap();
    let (device, _words) = Device::created();
    connect(&device, &remote);
    let mut settings = device.ask(&GetSettings).unwrap();
    settings.theme = Theme::Dark;
    device.ask(&SetSettings { settings }).unwrap();
    let check = device.ask(&CheckForget).unwrap();
    let expected = ForgetCheck {
        remote: RemoteKind::Folder,
        unsynced: 0,
    };
    assert_eq!(check, expected, "everything reached the folder");
    let before = files_under(remote.path());
    let old_id = device.manager.lock().device.id;
    assert_eq!(
        forget(&device, "Forget", false).unwrap(),
        SessionState::NoVault
    );
    assert_eq!(
        files_under(remote.path()),
        before,
        "the sync place is untouched"
    );
    assert!(
        !device.manager.paths.format().join("vault").exists(),
        "local copy gone"
    );
    assert!(
        !device.manager.paths.remote().exists(),
        "remote settings gone"
    );
    assert_ne!(
        device.manager.lock().device.id,
        old_id,
        "a new device identity"
    );
    let device = device.restart(Fence::Dev);
    assert_eq!(
        device.state(),
        SessionState::NoVault,
        "a restart opens nothing"
    );
    assert_eq!(
        device.ask(&GetSettings).unwrap().theme,
        Theme::System,
        "default settings"
    );
    let status = device.ask(&wa_api::GetSession).unwrap();
    assert_eq!(status.sync, None, "no remote any more");
}

#[test]
fn unsynced_changes_need_consent() {
    let remote = tempfile::tempdir().unwrap();
    let (device, _words) = Device::created();
    connect(&device, &remote);
    write(
        &device,
        demo_page_id("s_arrival"),
        "Changed after the last sync.",
    );
    assert_eq!(
        device.ask(&CheckForget).unwrap().unsynced,
        1,
        "one page waits"
    );
    let refused = forget(&device, "forget", false).unwrap_err();
    assert!(matches!(refused, ApiError::Invalid(_)), "{refused:?}");
    assert!(
        device.vault_dir().join("vault.json").exists(),
        "nothing removed"
    );
    assert_eq!(
        forget(&device, "forget", true).unwrap(),
        SessionState::NoVault
    );
}

#[test]
fn without_a_remote_every_file_counts_and_the_word_is_required() {
    let (device, _words) = Device::created();
    let check = device.ask(&CheckForget).unwrap();
    assert_eq!(check.remote, RemoteKind::None, "never synced");
    assert!(check.unsynced > 1, "the only copy: {check:?}");
    for typed in ["", "forgot", "yes"] {
        let refused = forget(&device, typed, true).unwrap_err();
        assert!(
            matches!(refused, ApiError::Invalid(_)),
            "{typed:?}: {refused:?}"
        );
    }
    assert_eq!(device.state(), SessionState::Unlocked, "still open");
    assert_eq!(
        forget(&device, " forget ", true).unwrap(),
        SessionState::NoVault
    );
    let again = device.ask(&CheckForget).unwrap();
    assert_eq!(again.unsynced, 0, "nothing left");
}

/// Android removes the app's data on uninstall; no backup may bring a vault back.
#[test]
fn android_never_backs_the_vault_up() {
    let main = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("gen/android/app/src/main");
    let manifest = std::fs::read_to_string(main.join("AndroidManifest.xml")).unwrap();
    for line in [
        r#"android:allowBackup="false""#,
        r#"android:fullBackupContent="false""#,
        r#"android:dataExtractionRules="@xml/data_extraction_rules""#,
    ] {
        assert!(manifest.contains(line), "manifest lacks {line}");
    }
    assert!(
        !manifest.contains("hasFragileUserData"),
        "no keep-data offer"
    );
    let rules = main.join("res/xml/data_extraction_rules.xml");
    let rules = std::fs::read_to_string(rules).unwrap();
    for section in ["cloud-backup", "device-transfer"] {
        let (_, inside) = rules.split_once(&format!("<{section}>")).unwrap();
        let (inside, _) = inside.split_once(&format!("</{section}>")).unwrap();
        for domain in [
            "root",
            "file",
            "database",
            "sharedpref",
            "device_root",
            "device_file",
        ] {
            let exclude = format!(r#"<exclude domain="{domain}" path="." />"#);
            assert!(inside.contains(&exclude), "{section} keeps {domain}");
        }
    }
}
