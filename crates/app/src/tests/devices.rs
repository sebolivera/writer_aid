//! "Lock other devices" (ADR 0020) through two whole apps sharing one remote: the answer,
//! an offline device, a request arriving mid-edit, and two requests made at once.

use wa_api::{
    GetSession, ListDevices, LockAnswer, LockOthers, LockVault, SessionState, SetLastOpen, SyncNow,
    SyncPhase,
};
use wa_domain::DeviceId;
use wa_workspace::demo_page_id;

use super::Device;
use super::join::{body, save, unlock};
use super::lineage::{PAGE, pair, settle};
use super::remote::Cloud;
use crate::fence::Fence;
use crate::session::check_idle;
use crate::session::obey::GRACE_MS;
use crate::tests::PASSPHRASE;

pub(super) fn id(device: &Device) -> DeviceId {
    device.manager.lock().device.id
}

/// How `other` answered `asking`'s last request, as `asking` lists it.
pub(super) fn answer(asking: &Device, other: &Device) -> LockAnswer {
    let list = asking.ask(&ListDevices).unwrap();
    let row = list.devices.iter().find(|row| row.id == id(other));
    row.map_or(LockAnswer::NotAsked, |row| row.answer)
}

pub(super) fn asked(device: &Device) -> Option<String> {
    device.ask(&GetSession).unwrap().lock_asked_by
}

/// Two devices that each wrote and synced their own state, so each lists the other.
pub(super) fn two(cloud: &Cloud) -> (Device, Device) {
    let (laptop, phone) = pair(cloud);
    let page = demo_page_id(PAGE);
    phone.ask(&SetLastOpen { page, cursor: 0 }).unwrap();
    settle(&[&laptop, &phone]);
    let rows = laptop.ask(&ListDevices).unwrap().devices;
    let row = rows.iter().find(|row| row.id == id(&phone)).unwrap();
    assert!(
        row.build.is_some() && row.seen.is_some(),
        "listed, with its build"
    );
    laptop.manager.clock.advance(1_000);
    phone.manager.clock.advance(1_000);
    (laptop, phone)
}

#[test]
fn a_device_asked_to_lock_answers_in_its_own_file_and_locks() {
    let cloud = Cloud::default();
    let (laptop, phone) = two(&cloud);
    let list = laptop.ask(&LockOthers).unwrap();
    assert!(list.devices[0].this_device, "this device first");
    assert!(list.asked.is_some(), "asked");
    assert_eq!(
        answer(&laptop, &phone),
        LockAnswer::Waiting,
        "not heard yet"
    );
    laptop.ask(&SyncNow).unwrap();
    phone.ask(&SyncNow).unwrap();
    assert!(asked(&phone).is_some(), "the phone's UI hears it");
    assert_eq!(phone.state(), SessionState::Unlocked, "and may save first");
    assert_eq!(asked(&laptop), None, "never its own request");
    phone.ask(&LockVault).unwrap();
    assert_eq!(phone.state(), SessionState::Locked, "locked");
    laptop.ask(&SyncNow).unwrap();
    assert_eq!(
        answer(&laptop, &phone),
        LockAnswer::Locked,
        "the answer arrived"
    );
    unlock(&phone, PASSPHRASE).unwrap();
    cloud.link(&phone).unwrap();
    settle(&[&laptop, &phone]);
    assert_eq!(asked(&phone), None, "answered once, it binds no more");
    assert_eq!(phone.state(), SessionState::Unlocked, "and stays open");
}

#[test]
fn text_saved_when_the_request_arrives_leaves_before_the_lock() {
    let cloud = Cloud::default();
    let (laptop, phone) = two(&cloud);
    laptop.ask(&LockOthers).unwrap();
    laptop.ask(&SyncNow).unwrap();
    phone.ask(&SyncNow).unwrap();
    assert!(asked(&phone).is_some(), "asked mid-edit");
    save(
        &phone,
        PAGE,
        "The synthetic line typed just before the lock.",
    );
    phone.ask(&LockVault).unwrap();
    assert_eq!(phone.state(), SessionState::Locked, "locked");
    laptop.ask(&SyncNow).unwrap();
    assert_eq!(
        body(&laptop, PAGE),
        "The synthetic line typed just before the lock.",
        "sent before locking"
    );
    assert_eq!(answer(&laptop, &phone), LockAnswer::Locked, "and answered");
}

#[test]
fn an_offline_device_is_waited_for_then_obeys_alone_after_the_grace() {
    let cloud = Cloud::default();
    let (laptop, phone) = two(&cloud);
    laptop.ask(&LockOthers).unwrap();
    laptop.ask(&SyncNow).unwrap();
    cloud.cut_after(0);
    let status = phone.ask(&SyncNow).unwrap();
    assert_eq!(status.phase, SyncPhase::Offline, "offline");
    assert_eq!(asked(&phone), None, "it cannot hear");
    assert_eq!(phone.state(), SessionState::Unlocked, "and stays open");
    cloud.heal();
    assert_eq!(answer(&laptop, &phone), LockAnswer::Waiting, "waited for");
    phone.ask(&SyncNow).unwrap();
    assert!(asked(&phone).is_some(), "back online, it hears");
    phone.manager.clock.advance(GRACE_MS - 1_000);
    check_idle(&phone.manager);
    assert_eq!(
        phone.state(),
        SessionState::Unlocked,
        "the UI has time to save"
    );
    phone.manager.clock.advance(1_000);
    check_idle(&phone.manager);
    assert_eq!(phone.state(), SessionState::Locked, "then it obeys alone");
    laptop.ask(&SyncNow).unwrap();
    assert_eq!(answer(&laptop, &phone), LockAnswer::Locked, "answered");
}

#[test]
fn a_device_obeying_offline_locks_and_answers_at_its_next_sync() {
    let cloud = Cloud::default();
    let (laptop, phone) = two(&cloud);
    laptop.ask(&LockOthers).unwrap();
    laptop.ask(&SyncNow).unwrap();
    phone.ask(&SyncNow).unwrap();
    cloud.cut_after(0);
    phone.ask(&LockVault).unwrap();
    assert_eq!(
        phone.state(),
        SessionState::Locked,
        "locked although offline"
    );
    cloud.heal();
    laptop.ask(&SyncNow).unwrap();
    assert_eq!(answer(&laptop, &phone), LockAnswer::Waiting, "not sent yet");
    unlock(&phone, PASSPHRASE).unwrap();
    cloud.link(&phone).unwrap();
    phone.ask(&SyncNow).unwrap();
    assert_eq!(asked(&phone), None, "already answered");
    laptop.ask(&SyncNow).unwrap();
    assert_eq!(
        answer(&laptop, &phone),
        LockAnswer::Locked,
        "the answer left"
    );
}

#[test]
fn of_two_requests_made_at_once_exactly_one_device_stays_open() {
    let cloud = Cloud::default();
    let (laptop, phone) = two(&cloud);
    laptop.ask(&LockOthers).unwrap();
    phone.ask(&LockOthers).unwrap();
    settle(&[&laptop, &phone]);
    let (winner, loser) = if id(&laptop) > id(&phone) {
        (&laptop, &phone)
    } else {
        (&phone, &laptop)
    };
    assert_eq!(asked(winner), None, "the higher request stands");
    assert!(asked(loser).is_some(), "the lower maker obeys it");
    loser.ask(&LockVault).unwrap();
    assert_eq!(loser.state(), SessionState::Locked, "locked");
    assert_eq!(
        winner.state(),
        SessionState::Unlocked,
        "the other stays open"
    );
    winner.ask(&SyncNow).unwrap();
    assert_eq!(answer(winner, loser), LockAnswer::Locked, "answered");
}

#[test]
fn a_request_here_at_unlock_is_answered_without_locking() {
    let cloud = Cloud::default();
    let (laptop, phone) = two(&cloud);
    laptop.ask(&LockOthers).unwrap();
    laptop.ask(&SyncNow).unwrap();
    phone.ask(&SyncNow).unwrap();
    assert!(asked(&phone).is_some(), "heard, then the app was closed");
    let phone = phone.restart(Fence::Dev);
    unlock(&phone, PASSPHRASE).unwrap();
    cloud.link(&phone).unwrap();
    settle(&[&phone, &laptop]);
    assert_eq!(asked(&phone), None, "the writer unlocked it since");
    assert_eq!(phone.state(), SessionState::Unlocked, "so it stays open");
    assert_eq!(
        answer(&laptop, &phone),
        LockAnswer::StillOpen,
        "yet it answers, saying so"
    );
}
