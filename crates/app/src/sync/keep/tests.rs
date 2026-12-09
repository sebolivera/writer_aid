//! Only a copy on disk that still holds exactly the version counts.

use std::fs;

use wa_domain::PageId;
use wa_vault::{ObjectKind, fsx};
use wa_workspace::demo_page_id;

use super::keep;
use crate::error::AppError;
use crate::load::Object;
use crate::tests::Device;

/// Keeps the demo page as it was when the test began.
fn keep_again(device: &Device, sealed: &[u8]) -> Result<(PageId, bool), AppError> {
    let object = Object {
        kind: ObjectKind::Page,
        id: *demo_page_id("s_lamp").as_bytes(),
    };
    let now = device.manager.clock.now();
    let mut inner = device.manager.lock();
    let open = inner.session.unlocked_mut().unwrap();
    let kept = keep(open, &device.manager.paths, (object, sealed, sealed), now)?;
    let (copy, new) = kept.unwrap();
    Ok((PageId::from_bytes(copy.id), new))
}

#[test]
fn a_copy_counts_only_while_its_file_holds_exactly_the_version() {
    let (device, _words) = Device::created();
    let pages = device.vault_dir().join("pages");
    let sealed = fs::read(pages.join(format!("{}.wa", demo_page_id("s_lamp")))).unwrap();
    let (first, new) = keep_again(&device, &sealed).unwrap();
    assert!(new, "a copy is made");
    assert_eq!(keep_again(&device, &sealed).unwrap(), (first, false));
    let file = pages.join(format!("{first}.wa"));
    let copy = fs::read(&file).unwrap();
    fs::remove_file(&file).unwrap();
    assert!(keep_again(&device, &sealed).is_err(), "only in memory");
    fsx::write_atomic(&file, &copy[..copy.len() - 1]).unwrap();
    assert!(keep_again(&device, &sealed).is_err(), "damaged");
    fsx::write_atomic(&file, &copy).unwrap();
    crate::tests::join::write(&device, first, "Reused as scratch.");
    let (second, made) = keep_again(&device, &sealed).unwrap();
    assert!(made && second != first, "an edited copy is followed by one");
    for call in [false, true] {
        let trashed = device.ask(&wa_api::TrashPage { id: second });
        trashed.unwrap();
        if call {
            device.ask(&wa_api::PurgePage { id: second }).unwrap();
        }
        let (used, again) = keep_again(&device, &sealed).unwrap();
        assert_eq!((used == second, again), (!call, call), "purged: {call}");
    }
}
