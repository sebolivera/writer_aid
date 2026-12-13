//! Auto-lock on idle time and after time in the background.

use wa_api::{Binder, GetSettings, SessionState, SetSettings, UnlockVault};

use super::{Device, PASSPHRASE};
use crate::session::{Event, check_idle};

fn auto_lock_after(device: &Device, minutes: u16) {
    let mut settings = device.ask(&GetSettings).unwrap();
    settings.auto_lock_minutes = minutes;
    device.ask(&SetSettings { settings }).unwrap();
}

#[test]
fn idle_time_locks_and_tells_the_ui() {
    let (device, _words) = Device::created();
    auto_lock_after(&device, 1);
    device.manager.clock.advance(59_000);
    check_idle(&device.manager);
    assert_eq!(device.state(), SessionState::Unlocked, "not yet");
    device.ask(&Binder).unwrap();
    device.manager.clock.advance(59_000);
    check_idle(&device.manager);
    assert_eq!(
        device.state(),
        SessionState::Unlocked,
        "a call resets the timer"
    );
    device.manager.clock.advance(2_000);
    check_idle(&device.manager);
    assert_eq!(
        device.state(),
        SessionState::Locked,
        "locked after a minute"
    );
    let events = device.events.lock().unwrap();
    assert!(
        matches!(events.last(), Some(Event::Session(status)) if status.state == SessionState::Locked),
        "the UI hears it"
    );
}

#[test]
fn auto_lock_cannot_be_turned_off_or_stretched() {
    let (device, _words) = Device::created();
    for minutes in [0, 61, 24 * 60] {
        let mut settings = device.ask(&GetSettings).unwrap();
        settings.auto_lock_minutes = minutes;
        assert!(
            device.ask(&SetSettings { settings }).is_err(),
            "{minutes} minutes refused"
        );
    }
    device.manager.clock.advance(30 * 24 * 3_600_000);
    check_idle(&device.manager);
    assert_eq!(device.state(), SessionState::Locked, "still locks");
}

#[test]
fn a_minute_in_the_background_locks() {
    let (device, _words) = Device::created();
    device.manager.backgrounded();
    device.manager.clock.advance(30_000);
    device.manager.foregrounded();
    assert_eq!(device.state(), SessionState::Unlocked, "a short trip away");
    device.manager.backgrounded();
    device.manager.clock.advance(61_000);
    check_idle(&device.manager);
    assert_eq!(device.state(), SessionState::Locked, "locked while away");
}

#[test]
fn quick_lock_locks_after_thirty_seconds_or_when_away() {
    let (device, _words) = Device::created();
    let mut settings = device.ask(&GetSettings).unwrap();
    settings.quick_lock = true;
    device.ask(&SetSettings { settings }).unwrap();
    device.manager.clock.advance(29_000);
    check_idle(&device.manager);
    assert_eq!(device.state(), SessionState::Unlocked, "not yet");
    device.manager.clock.advance(1_000);
    check_idle(&device.manager);
    assert_eq!(device.state(), SessionState::Locked, "thirty seconds");
    let unlock = UnlockVault {
        passphrase: PASSPHRASE.to_owned(),
    };
    device.ask(&unlock).unwrap();
    device.manager.backgrounded();
    device.manager.clock.advance(1);
    device.manager.foregrounded();
    assert_eq!(device.state(), SessionState::Locked, "away even briefly");
}
