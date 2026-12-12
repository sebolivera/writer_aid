//! Reading marks between two devices: edits on both sides are both kept, a deletion is a
//! marker, and a purge takes the page's marks with it, also late ones (ADR 0019).

use wa_api::{AddMark, DeleteMark, EditMark, ListMarks, MarkRow, PurgePage, SyncNow, TrashPage};
use wa_domain::{MarkId, MarkKind, MarkRecord};
use wa_vault::ObjectKind;
use wa_workspace::demo_page_id;

use super::Device;
use super::join::save;
use super::lineage::{pair, settle};
use super::remote::Cloud;
use crate::load::{self, Object, Read};

const PAGE: &str = "s_lamp";
const TEXT: &str = "The lamp burned all night. Nobody came to the harbour.";

fn add(device: &Device, quote: &str) -> MarkId {
    let from = TEXT.find(quote).unwrap();
    let call = AddMark {
        page: demo_page_id(PAGE),
        from: u32::try_from(from).unwrap(),
        to: u32::try_from(from + quote.len()).unwrap(),
        kind: MarkKind::Fix,
        note: "First note.".to_owned(),
    };
    device.ask(&call).unwrap()
}

fn edit(device: &Device, id: MarkId, note: &str) {
    let call = EditMark {
        id,
        kind: MarkKind::Check,
        note: note.to_owned(),
    };
    device.ask(&call).unwrap();
}

/// The notes of the marks on the page, but for the demo's own mark there (it has none).
fn notes(device: &Device) -> Vec<String> {
    let rows: Vec<MarkRow> = device.ask(&ListMarks).unwrap();
    let ours = rows
        .into_iter()
        .filter(|row| row.page == demo_page_id(PAGE) && !row.note.is_empty());
    let mut notes: Vec<String> = ours.map(|row| row.note).collect();
    notes.sort();
    notes
}

/// The mark `id` as stored on `device`.
fn stored(device: &Device, id: MarkId) -> Option<MarkRecord> {
    let mut inner = device.manager.lock();
    let vault = inner.session.unlocked_mut()?.vault();
    let object = Object {
        kind: ObjectKind::Mark,
        id: *id.as_bytes(),
    };
    match load::read::<MarkRecord>(vault, object) {
        Read::Found((record, _lineage)) => Some(record),
        Read::Absent | Read::Newer | Read::Unreadable => None,
    }
}

#[test]
fn a_mark_edited_on_two_devices_keeps_both_notes() {
    let cloud = Cloud::default();
    let (laptop, phone) = pair(&cloud);
    save(&laptop, PAGE, TEXT);
    let id = add(&laptop, "Nobody came");
    settle(&[&laptop, &phone]);
    assert_eq!(notes(&phone), ["First note."], "the mark travelled");
    edit(&laptop, id, "Laptop note.");
    edit(&phone, id, "Phone note.");
    settle(&[&laptop, &phone]);
    for device in [&laptop, &phone] {
        assert_eq!(
            notes(device),
            ["Laptop note.", "Phone note."],
            "nothing lost"
        );
    }
    edit(&phone, id, "Settled.");
    settle(&[&laptop, &phone]);
    assert_eq!(notes(&laptop), notes(&phone), "and it settles");
}

#[test]
fn a_deleted_mark_is_a_marker_and_an_edit_elsewhere_survives() {
    let cloud = Cloud::default();
    let (laptop, phone) = pair(&cloud);
    save(&laptop, PAGE, TEXT);
    let id = add(&laptop, "lamp");
    let kept = add(&laptop, "harbour");
    settle(&[&laptop, &phone]);
    laptop.ask(&DeleteMark { id: kept }).unwrap();
    settle(&[&laptop, &phone]);
    assert!(
        matches!(stored(&phone, kept), Some(MarkRecord::Gone(_))),
        "a marker"
    );
    assert_eq!(notes(&phone), ["First note."], "gone from the queue");
    laptop.ask(&DeleteMark { id }).unwrap();
    edit(&phone, id, "Edited meanwhile.");
    settle(&[&laptop, &phone]);
    for device in [&laptop, &phone] {
        assert_eq!(notes(device), ["Edited meanwhile."], "the edit is kept");
    }
}

#[test]
fn purging_a_page_turns_its_marks_into_markers_even_late_ones() {
    let cloud = Cloud::default();
    let (laptop, phone) = pair(&cloud);
    save(&laptop, PAGE, TEXT);
    let early = add(&laptop, "lamp");
    settle(&[&laptop, &phone]);
    let late = add(&phone, "harbour");
    let page = demo_page_id(PAGE);
    laptop.ask(&TrashPage { id: page }).unwrap();
    laptop.ask(&PurgePage { id: page }).unwrap();
    assert!(
        matches!(stored(&laptop, early), Some(MarkRecord::Gone(_))),
        "at once"
    );
    phone.ask(&SyncNow).unwrap();
    laptop.ask(&SyncNow).unwrap();
    settle(&[&laptop, &phone]);
    for device in [&laptop, &phone] {
        for id in [early, late] {
            assert!(
                matches!(stored(device, id), Some(MarkRecord::Gone(_))),
                "{id}"
            );
        }
        assert!(notes(device).is_empty(), "no mark left");
    }
}

#[test]
fn a_mark_edited_while_its_page_is_purged_elsewhere_stays_listed_as_a_conflict() {
    let cloud = Cloud::default();
    let (laptop, phone) = pair(&cloud);
    save(&laptop, PAGE, TEXT);
    let id = add(&laptop, "harbour");
    settle(&[&laptop, &phone]);
    let page = demo_page_id(PAGE);
    laptop.ask(&TrashPage { id: page }).unwrap();
    laptop.ask(&PurgePage { id: page }).unwrap();
    edit(&phone, id, "Edited during the purge.");
    settle(&[&laptop, &phone]);
    for device in [&laptop, &phone] {
        let rows: Vec<MarkRow> = device.ask(&ListMarks).unwrap();
        let kept: Vec<_> = rows.iter().filter(|row| row.conflict).collect();
        assert_eq!(kept.len(), 1, "kept once, never swept");
        assert_eq!(kept[0].note, "Edited during the purge.");
        assert!(kept[0].page_gone, "its page is gone");
        assert!(device.ask(&SyncNow).unwrap().conflicts >= 1, "in the badge");
    }
}
