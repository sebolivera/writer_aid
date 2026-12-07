//! The UI's real save queue against the real session, with sync in between.

use wa_api::{ListSnapshots, RestoreSnapshot, TakeSnapshot};
#[cfg(unix)]
use wa_api::{LockVault, SyncNow};
use wa_workspace::demo_page_id;

use super::Device;
#[cfg(unix)]
use super::PASSPHRASE;
use super::copies::texts;
#[cfg(unix)]
use super::join::unlock;
use super::join::{body, save};
use super::lineage::{PAGE, count, pair, settle};
use super::remote::Cloud;
pub(super) use super::screen::Editor;

/// Lets the disk of `device` take pages, or refuses every write of one.
///
/// Unix only: Windows has no plain per-folder write refusal, so there it does nothing and
/// the tests that need a refusal run on Unix alone.
pub(super) fn disk(device: &Device, works: bool) {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        let mode = if works { 0o700 } else { 0o500 };
        let pages = device.vault_dir().join("pages");
        std::fs::set_permissions(pages, std::fs::Permissions::from_mode(mode)).unwrap();
    }
    #[cfg(not(unix))]
    let _: (&Device, bool) = (device, works);
}

fn assert_kept(devices: [&Device; 2], owed: &[&str]) {
    settle(&devices);
    for device in devices {
        for text in owed {
            assert!(texts(device).contains(*text), "lost {text}");
        }
    }
}

#[test]
fn details_saved_over_a_synced_body_never_hide_it_from_the_next_keystroke() {
    for change in [true, false] {
        let cloud = Cloud::default();
        let (laptop, phone) = pair(&cloud);
        let mut editor = Editor::open(&laptop);
        save(&phone, PAGE, "From the phone.");
        settle(&[&phone, &laptop]);
        assert_eq!(body(&laptop, PAGE), "From the phone.", "downloaded");
        let synopsis = if change { "A new synopsis" } else { "" };
        editor.type_synopsis(synopsis);
        editor.pump(&laptop);
        for text in ["x", "xy", "xyz"] {
            editor.type_text(text);
            editor.pump(&laptop);
        }
        let conflicts = laptop.ask(&wa_api::GetSession).unwrap().sync.unwrap();
        assert_eq!(conflicts.conflicts, 1, "one copy, shown at once");
        assert_kept([&laptop, &phone], &["From the phone.", "xyz"]);
        let copies = count(&phone, "From the phone.");
        assert!(copies <= 2, "with and without the new synopsis: {copies}");
    }
}

#[cfg(unix)]
#[test]
fn a_failed_save_keeps_its_base_when_the_page_is_opened_again() {
    for lock in [false, true] {
        let cloud = Cloud::default();
        let (laptop, phone) = pair(&cloud);
        let mut editor = Editor::open(&laptop);
        editor.type_text("Typed while the disk refused.");
        if lock {
            laptop.ask(&LockVault).unwrap();
            editor.pump(&laptop);
        } else {
            disk(&laptop, false);
            editor.pump(&laptop);
            disk(&laptop, true);
        }
        assert!(editor.queue.waiting(), "failed");
        save(&phone, PAGE, "From the phone.");
        phone.ask(&SyncNow).unwrap();
        unlock(&laptop, PASSPHRASE).unwrap();
        cloud.link(&laptop).unwrap();
        assert_eq!(body(&laptop, PAGE), "From the phone.", "downloaded");
        assert!(editor.reopen(&laptop), "the writer hears about it");
        assert_eq!(editor.text, "Typed while the disk refused.", "still shown");
        editor.pump(&laptop);
        let owed = ["From the phone.", "Typed while the disk refused."];
        assert_kept([&laptop, &phone], &owed);
    }
}

#[test]
fn a_refresh_shows_synced_text_but_never_over_unsaved_typing() {
    let cloud = Cloud::default();
    let (laptop, phone) = pair(&cloud);
    let mut editor = Editor::open(&laptop);
    save(&phone, PAGE, "First from the phone.");
    settle(&[&phone, &laptop]);
    assert!(!editor.refresh(&laptop), "nothing unsaved");
    assert_eq!(editor.text, "First from the phone.", "shown");
    editor.type_text("Built on the first.");
    save(&phone, PAGE, "Second from the phone.");
    settle(&[&phone, &laptop]);
    assert!(editor.refresh(&laptop), "the writer is told");
    assert_eq!(editor.text, "Built on the first.", "typing stays");
    editor.pump(&laptop);
    let owed = ["Built on the first.", "Second from the phone."];
    assert_kept([&laptop, &phone], &owed);
}

#[test]
fn a_restored_snapshot_is_kept_when_typing_during_the_restore_is_saved() {
    let cloud = Cloud::default();
    let (laptop, phone) = pair(&cloud);
    let id = demo_page_id(PAGE);
    save(&laptop, PAGE, "The snapshot.");
    let label = "kept".to_owned();
    laptop.ask(&TakeSnapshot { id, label }).unwrap();
    save(&laptop, PAGE, "After the snapshot.");
    let mut editor = Editor::open(&laptop);
    let snapshot = laptop.ask(&ListSnapshots { id }).unwrap()[0].id;
    laptop.ask(&RestoreSnapshot { snapshot }).unwrap();
    editor.type_text("Typed meanwhile.");
    assert!(
        editor.reopen(&laptop),
        "typing stays, and the writer is told"
    );
    editor.pump(&laptop);
    assert_kept([&laptop, &phone], &["The snapshot.", "Typed meanwhile."]);
}

#[test]
fn a_refresh_never_delays_the_auto_lock() {
    let (laptop, _words) = Device::created();
    let before = laptop.manager.lock().activity;
    laptop.manager.clock.advance(30_000);
    Editor::default().refresh(&laptop);
    assert_eq!(laptop.manager.lock().activity, before, "not activity");
    Editor::open(&laptop);
    assert!(laptop.manager.lock().activity > before, "any other call is");
}
