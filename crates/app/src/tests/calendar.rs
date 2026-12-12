//! The story calendar edited on two devices at once: one is used, the other is kept.

use wa_api::{GetCalendar, SetCalendar, TrashPage};
use wa_domain::StoryCalendar;

use super::Device;
use super::lineage::{pair, settle};
use super::remote::Cloud;

/// Changes the calendar as a writer who saw the one in use.
fn edit(device: &Device, change: impl FnOnce(&mut StoryCalendar)) -> StoryCalendar {
    let base = device.ask(&GetCalendar).unwrap().calendar;
    let mut calendar = base.clone();
    change(&mut calendar);
    device
        .ask(&SetCalendar {
            calendar: calendar.clone(),
            base,
        })
        .unwrap();
    calendar
}

#[test]
fn a_calendar_changed_on_two_devices_keeps_both_versions() {
    let cloud = Cloud::default();
    let (laptop, phone) = pair(&cloud);
    settle(&[&laptop, &phone]);
    let on_laptop = edit(&laptop, |calendar| calendar.first_year = 1);
    let on_phone = edit(&phone, |calendar| calendar.weekdays.clear());
    settle(&[&laptop, &phone]);
    let views = [&laptop, &phone].map(|device| device.ask(&GetCalendar).unwrap());
    assert_eq!(views[0], views[1], "both devices agree");
    let view = &views[0];
    let mut held: Vec<&StoryCalendar> = view.others.iter().map(|other| &other.calendar).collect();
    held.push(&view.calendar);
    assert_eq!(held.len(), 2, "one in use, one kept: {}", view.others.len());
    for version in [&on_laptop, &on_phone] {
        assert!(held.contains(&version), "no version is lost");
    }
    let kept = view.others[0].clone();
    let base = view.calendar.clone();
    laptop
        .ask(&SetCalendar {
            calendar: kept.calendar.clone(),
            base,
        })
        .unwrap();
    settle(&[&laptop, &phone]);
    let chosen = phone.ask(&GetCalendar).unwrap().calendar;
    assert_eq!(
        chosen, kept.calendar,
        "picking the other version reaches every device"
    );
}

#[test]
fn calendars_made_offline_on_two_devices_settle_on_the_older_one() {
    let cloud = Cloud::default();
    let (laptop, phone) = pair(&cloud);
    let demo = laptop.ask(&GetCalendar).unwrap().page.unwrap();
    laptop.ask(&TrashPage { id: demo }).unwrap();
    settle(&[&laptop, &phone]);
    assert_eq!(phone.ask(&GetCalendar).unwrap().page, None, "none in use");
    let first = edit(&laptop, |calendar| calendar.first_year = 1);
    phone.manager.clock.advance(5_000);
    let later = edit(&phone, |calendar| calendar.first_year = 500);
    settle(&[&laptop, &phone]);
    for device in [&laptop, &phone] {
        let view = device.ask(&GetCalendar).unwrap();
        assert_eq!(view.calendar, first, "the older one, on every device");
        let others: Vec<&StoryCalendar> = view.others.iter().map(|o| &o.calendar).collect();
        assert_eq!(others, [&later], "the newer one is offered");
    }
}
