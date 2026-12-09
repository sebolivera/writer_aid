//! Counters of changes made on this device, so the binder, the wiki, the snapshot and
//! relationship lists reload after the writing screens save, create, move, trash, snapshot
//! or relate something.
//!
//! They live outside every component: the binder pane and the page screen are siblings.

use leptos::prelude::{ArcRwSignal, Get, Set, Update};
use wa_domain::{PageId, Status};

thread_local! {
    static PAGES: ArcRwSignal<u64> = ArcRwSignal::new(0);
    static SNAPSHOTS: ArcRwSignal<u64> = ArcRwSignal::new(0);
    static RELATIONS: ArcRwSignal<u64> = ArcRwSignal::new(0);
    static STATUS: ArcRwSignal<Option<(PageId, Status)>> = ArcRwSignal::new(None);
}

/// Says that pages changed.
pub fn bump() {
    PAGES.with(|count| count.update(|count| *count = count.wrapping_add(1)));
}

/// The page change count (tracked): read it in an effect to reload when pages change.
pub fn track() -> u64 {
    PAGES.with(Get::get)
}

/// Says that snapshots were taken or restored.
pub fn bump_snapshots() {
    SNAPSHOTS.with(|count| count.update(|count| *count = count.wrapping_add(1)));
}

/// The snapshot change count (tracked).
pub fn track_snapshots() -> u64 {
    SNAPSHOTS.with(Get::get)
}

/// Says that relationships were added, changed or removed.
pub fn bump_relations() {
    RELATIONS.with(|count| count.update(|count| *count = count.wrapping_add(1)));
}

/// The relationship change count (tracked).
pub fn track_relations() -> u64 {
    RELATIONS.with(Get::get)
}

/// Asks the page screen to set the status of the page it shows (so its own copy of the
/// metadata stays current).
pub fn ask_status(id: PageId, status: Status) {
    STATUS.with(|asked| asked.set(Some((id, status))));
}

/// The status change asked for, taken (tracked).
pub fn take_status() -> Option<(PageId, Status)> {
    STATUS.with(|asked| {
        let wanted = asked.get();
        if wanted.is_some() {
            asked.set(None);
        }
        wanted
    })
}
