//! "Lock other devices" (ADR 0020) under trouble: a round cut halfway, clocks that
//! disagree, and the app coming back to the foreground.

use wa_api::{LockAnswer, LockOthers, LockVault, SessionState, SyncNow};

use super::devices::{answer, asked, two};
use super::join::{body, save, unlock};
use super::lineage::{PAGE, settle};
use super::remote::Cloud;
use crate::session::check_idle;
use crate::session::obey::GRACE_MS;
use crate::tests::PASSPHRASE;

const TEXT: &str = "The synthetic line that must leave before the answer.";

#[test]
fn the_answer_never_leaves_before_the_changes() {
    for cut in 0..6 {
        let cloud = Cloud::default();
        let (laptop, phone) = two(&cloud);
        laptop.ask(&LockOthers).unwrap();
        laptop.ask(&SyncNow).unwrap();
        phone.ask(&SyncNow).unwrap();
        assert!(asked(&phone).is_some(), "asked");
        save(&phone, PAGE, TEXT);
        cloud.cut_after(cut);
        phone.ask(&LockVault).unwrap();
        assert_eq!(phone.state(), SessionState::Locked, "locked anyway, {cut}");
        cloud.heal();
        laptop.ask(&SyncNow).unwrap();
        if answer(&laptop, &phone) == LockAnswer::Locked {
            assert_eq!(body(&laptop, PAGE), TEXT, "answered after the text, {cut}");
        }
        unlock(&phone, PASSPHRASE).unwrap();
        cloud.link(&phone).unwrap();
        settle(&[&phone, &laptop]);
        assert_eq!(body(&laptop, PAGE), TEXT, "the text left, {cut}");
        assert_eq!(
            answer(&laptop, &phone),
            LockAnswer::Locked,
            "then the answer, {cut}"
        );
        assert_eq!(asked(&phone), None, "and it binds no more, {cut}");
    }
}

#[test]
fn a_request_brought_by_the_first_round_after_unlock_binds() {
    let cloud = Cloud::default();
    let (laptop, phone) = two(&cloud);
    phone.ask(&LockVault).unwrap();
    laptop.ask(&LockOthers).unwrap();
    laptop.ask(&SyncNow).unwrap();
    unlock(&phone, PASSPHRASE).unwrap();
    cloud.link(&phone).unwrap();
    assert!(
        asked(&phone).is_some(),
        "made while it was locked: it binds"
    );
    phone.ask(&LockVault).unwrap();
    assert_eq!(phone.state(), SessionState::Locked, "locked");
    laptop.ask(&SyncNow).unwrap();
    assert_eq!(answer(&laptop, &phone), LockAnswer::Locked, "answered");
}

#[test]
fn clocks_that_disagree_change_nothing() {
    let cloud = Cloud::default();
    let (laptop, phone) = two(&cloud);
    laptop.manager.clock.advance(-86_400_000);
    laptop.ask(&LockOthers).unwrap();
    laptop.ask(&SyncNow).unwrap();
    phone.ask(&SyncNow).unwrap();
    assert!(
        asked(&phone).is_some(),
        "made a day before its unlock by the laptop's clock, yet after it"
    );
    phone.ask(&LockVault).unwrap();
    laptop.ask(&SyncNow).unwrap();
    assert_eq!(answer(&laptop, &phone), LockAnswer::Locked, "obeyed");
}

#[test]
fn coming_back_to_the_foreground_leaves_the_sync_to_the_timer() {
    let cloud = Cloud::default();
    let (laptop, phone) = two(&cloud);
    laptop.ask(&LockOthers).unwrap();
    laptop.ask(&SyncNow).unwrap();
    phone.ask(&SyncNow).unwrap();
    phone.manager.clock.advance(GRACE_MS);
    phone.manager.foregrounded();
    assert_eq!(
        phone.state(),
        SessionState::Unlocked,
        "the main thread returns at once"
    );
    check_idle(&phone.manager);
    assert_eq!(phone.state(), SessionState::Locked, "the timer obeys");
    laptop.ask(&SyncNow).unwrap();
    assert_eq!(answer(&laptop, &phone), LockAnswer::Locked, "answered");
}
