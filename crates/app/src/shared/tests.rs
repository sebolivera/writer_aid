//! Shared text: filed while unlocked, held in RAM only while locked, filed at the unlock.

use wa_api::{ListInbox, LockVault, UnlockVault};

use super::{MAX_CHARS, MAX_HELD, receive};
use crate::tests::{Device, PASSPHRASE, files_under};

const CANARY: &str = "CANARY-SHARED-5e1d a quote from a synthetic web page";

fn inbox_has(device: &Device, text: &str) -> bool {
    device
        .ask(&ListInbox)
        .unwrap()
        .iter()
        .any(|capture| text.starts_with(capture.title.as_str()))
}

#[test]
fn shared_text_lands_in_the_inbox_while_unlocked() {
    let (device, _words) = Device::created();
    let report = receive(&device.manager, vec![CANARY.to_owned()], false, 0);
    assert_eq!((report.filed, report.held), (1, 0), "filed at once");
    assert!(inbox_has(&device, CANARY), "a capture");
    let again = receive(&device.manager, Vec::new(), true, 0);
    assert_eq!(again.filed, 0, "counted once");
    assert!(again.open_capture, "the shortcut is passed on");
}

#[test]
fn shared_text_waits_in_memory_while_locked() {
    let (device, _words) = Device::created();
    device.ask(&LockVault).unwrap();
    let report = receive(&device.manager, vec![CANARY.to_owned()], false, 0);
    assert_eq!((report.filed, report.held), (0, 1), "held");
    for (path, bytes) in files_under(device.dir.path()) {
        let found = bytes
            .windows(CANARY.len())
            .any(|window| window == CANARY.as_bytes());
        assert!(!found, "plain text on disk: {}", path.display());
    }
    let unlock = UnlockVault {
        passphrase: PASSPHRASE.to_owned(),
    };
    device.ask(&unlock).unwrap();
    let after = receive(&device.manager, Vec::new(), false, 0);
    assert_eq!((after.filed, after.held), (1, 0), "filed at the unlock");
    assert!(inbox_has(&device, CANARY), "a capture");
}

#[test]
fn blank_text_is_dropped_and_long_text_cut() {
    let (device, _words) = Device::created();
    device.ask(&LockVault).unwrap();
    let long = "x".repeat(MAX_CHARS + 10);
    let report = receive(&device.manager, vec!["  \n ".to_owned(), long], false, 0);
    assert_eq!(report.held, 1, "blank dropped");
    let first = device
        .manager
        .lock()
        .shared
        .held
        .first()
        .map(|text| text.chars().count());
    assert_eq!(first, Some(MAX_CHARS), "cut");
    let many = (0..MAX_HELD + 5).map(|n| format!("note {n}")).collect();
    let bounded = receive(&device.manager, many, false, 0);
    assert_eq!(bounded.held, u32::try_from(MAX_HELD).unwrap(), "bounded");
    assert_eq!(
        bounded.dropped, 6,
        "the cut text and five more, oldest first"
    );
    let plugin = receive(&device.manager, Vec::new(), false, 3);
    assert_eq!(plugin.dropped, 3, "the plugin's drops are reported once");
}
