use super::{LockAck, LockOrder, LockRequest, MAX_EPOCH_JUMP, answered, lock_due, next_lock_epoch};
use crate::device::DeviceState;
use crate::ids::DeviceId;
use crate::page::Extra;
use crate::time::Timestamp;

fn id(byte: u8) -> DeviceId {
    DeviceId::from_bytes([byte; 16])
}

fn device(byte: u8) -> DeviceState {
    DeviceState::new(id(byte), format!("Device {byte}"))
}

fn asking(byte: u8, epoch: u64) -> DeviceState {
    let mut state = device(byte);
    state.lock_request = Some(LockRequest {
        epoch,
        at: Timestamp::from_millis(i64::try_from(epoch).unwrap_or(1) * 10),
        extra: Extra::new(),
    });
    state
}

fn answer(state: &mut DeviceState, epoch: u64, by: u8) {
    state.lock_ack = Some(LockAck {
        epoch,
        by: id(by),
        at: Timestamp::from_millis(1),
        stayed_open: false,
        extra: Extra::new(),
    });
}

#[test]
fn a_request_binds_every_other_device_until_it_answers() {
    let laptop = asking(1, 1);
    let mut phone = device(2);
    let due = lock_due([&laptop, &phone], id(2)).unwrap();
    assert_eq!(
        due.order,
        LockOrder {
            epoch: 1,
            by: id(1)
        },
        "the phone obeys"
    );
    assert_eq!(
        due.at,
        Timestamp::from_millis(10),
        "with the time it was made"
    );
    assert_eq!(
        lock_due([&laptop, &phone], id(1)),
        None,
        "never its own request"
    );
    assert_eq!(answered(&laptop, &phone), Some(false), "not answered yet");
    answer(&mut phone, 1, 1);
    assert_eq!(lock_due([&laptop, &phone], id(2)), None, "answered once");
    assert_eq!(answered(&laptop, &phone), Some(true), "the laptop sees it");
    assert_eq!(answered(&phone, &laptop), None, "the phone asked nothing");
}

#[test]
fn of_two_requests_made_at_once_the_higher_stands() {
    let low = asking(1, 3);
    let high = asking(2, 3);
    assert_eq!(
        lock_due([&low, &high], id(2)),
        None,
        "the higher maker stays open"
    );
    let lower = lock_due([&low, &high], id(1)).unwrap();
    assert_eq!(lower.order.by, id(2), "the lower maker obeys the higher");
    let mut tablet = device(3);
    let third = lock_due([&low, &high, &tablet], id(3)).unwrap();
    assert_eq!(third.order.by, id(2), "a third device obeys the highest");
    answer(&mut tablet, 3, 2);
    assert_eq!(answered(&low, &tablet), Some(true), "which answers both");
    assert_eq!(
        lock_due([&low, &high, &tablet], id(3)),
        None,
        "and binds no more"
    );
}

#[test]
fn a_new_request_is_above_everything_seen() {
    assert_eq!(next_lock_epoch([&device(1)]), 1, "the first");
    let mut phone = device(2);
    answer(&mut phone, 7, 9);
    assert_eq!(
        next_lock_epoch([&asking(1, 4), &phone]),
        8,
        "above answers too"
    );
    let later = asking(1, 8);
    assert!(
        lock_due([&later, &phone], id(2)).is_some(),
        "so it binds again"
    );
}

#[test]
fn a_huge_epoch_outranks_nothing() {
    let forged = asking(9, u64::MAX);
    let mut phone = device(2);
    answer(&mut phone, 3, 1);
    assert_eq!(
        lock_due([&forged, &phone], id(2)),
        None,
        "a forged request binds no one"
    );
    let epoch = next_lock_epoch([&forged, &phone]);
    assert_eq!(epoch, 4, "and later requests ignore it");
    let laptop = asking(1, epoch);
    let due = lock_due([&forged, &phone, &laptop], id(2)).unwrap();
    assert_eq!(due.order.by, id(1), "so the owner's request binds again");
    let far = asking(9, 3 + MAX_EPOCH_JUMP);
    assert!(
        lock_due([&far, &phone], id(2)).is_some(),
        "a jump within bounds still counts"
    );
}
