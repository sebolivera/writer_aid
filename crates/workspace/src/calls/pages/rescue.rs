//! Saves to a page that is gone here: purged on another device, or never known. What the
//! writer typed is stored at once, in a new page tagged `conflict`, and the reply names it.
//!
//! One gone page gets one rescue page per device: a retry or a late save goes there by the
//! usual rules, after a lock too. Rescue ids are derived from the gone page and the device,
//! so nothing has to remember them. The save queue follows the reply, so later saves go
//! there directly. A rescue page that is purged in turn gets the next id.

use wa_api::saving::rescued;
use wa_api::{ApiError, EditableMeta, SaveBody, SaveMeta, Saved};
use wa_domain::{DeviceId, Extra, Id, Page, PageId, PageMeta, builtin};

use super::details;
use crate::ctx::Ctx;
use crate::state::{State, blank_meta, invalid, kind_key};
use crate::tree;

/// Title of a rescue page when nothing is known about the page that is gone.
const UNKNOWN: &str = "Rescued text";

/// `page.save_text` for a page that is gone.
pub(super) fn body(cx: &mut Ctx<'_>, call: SaveBody) -> Result<Saved, ApiError> {
    if let Some(to) = rescue_of(cx.state, call.id) {
        let saved = super::save_body(cx, SaveBody { id: to, ..call })?;
        return Ok(moved(saved, to));
    }
    let mut page = start(cx, call.id)?;
    page.body = call.body;
    keep(cx, page)
}

/// `page.save_details` for a page that is gone.
pub(super) fn details(cx: &mut Ctx<'_>, call: SaveMeta) -> Result<Saved, ApiError> {
    if let Some(to) = rescue_of(cx.state, call.id) {
        let saved = super::save_meta(cx, SaveMeta { id: to, ..call })?;
        return Ok(moved(saved, to));
    }
    let mut page = start(cx, call.id)?;
    details::put(&mut page, rescued(&call.meta));
    keep(cx, page)
}

/// How many rescue pages one gone page can get on one device.
const MAX_RESCUES: u8 = 64;
const FNV_OFFSET: u128 = 0x6C62_272E_07BB_0142_62B8_2175_6295_C58D;
const FNV_PRIME: u128 = 0x0000_0000_0100_0000_0000_0000_0000_013B;

/// The id of rescue number `n` of `gone` made on device `me`: 128-bit FNV-1a, so the
/// same after a lock and different on every device.
fn rescue_id(gone: PageId, me: DeviceId, n: u8) -> PageId {
    let key = format!("writer-aid-rescue:{n}:{gone}:{me}");
    let mut hash = FNV_OFFSET;
    for byte in key.bytes() {
        hash ^= u128::from(byte);
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    Id::from_bytes(hash.to_be_bytes())
}

/// Whether `id` was ever used here: a page, or one purged.
fn used(state: &State, id: PageId) -> bool {
    state.pages.contains_key(&id)
        || state.tombstones.contains_key(&id)
        || state.gone.contains_key(&id)
}

/// The newest rescue page of `gone` made here, while it is there.
fn rescue_of(state: &State, gone: PageId) -> Option<PageId> {
    let ids = (0..MAX_RESCUES).map(|n| rescue_id(gone, state.me, n));
    let made = ids.take_while(|id| used(state, *id));
    made.filter(|id| state.pages.contains_key(id)).last()
}

/// The id of the next rescue page of `gone`.
fn next_rescue(state: &State, gone: PageId) -> Result<PageId, ApiError> {
    let mut ids = (0..MAX_RESCUES).map(|n| rescue_id(gone, state.me, n));
    ids.find(|id| !used(state, *id))
        .ok_or_else(|| invalid("this page was rescued too often"))
}

const fn moved(saved: Saved, to: PageId) -> Saved {
    Saved {
        moved_to: Some(to),
        ..saved
    }
}

/// A new page holding what is known of `gone`: its last version seen since unlock, else
/// its newest snapshot, else nothing. Tagged and titled as a copy, placed where it was.
fn start(cx: &Ctx<'_>, gone: PageId) -> Result<Page, ApiError> {
    let note = blank_meta(kind_key(builtin::NOTE)?, UNKNOWN.to_owned(), cx.now);
    let unknown = (note, String::new(), Extra::new());
    let (meta, body, extra) = last_known(cx.state, gone).unwrap_or(unknown);
    let parent = meta.parent.filter(|parent| cx.state.live(*parent).is_ok());
    let rank = tree::rank_after(cx.state, parent, None, None)?;
    let mut page = Page {
        id: next_rescue(cx.state, gone)?,
        meta: PageMeta {
            parent,
            rank,
            created: cx.now,
            updated: cx.now,
            trashed: None,
            ..meta
        },
        body,
        extra,
    };
    let details = rescued(&EditableMeta::of(&page.meta));
    details::put(&mut page, details);
    Ok(page)
}

fn last_known(state: &State, gone: PageId) -> Option<(PageMeta, String, Extra)> {
    if let Some(page) = state.gone.get(&gone) {
        return Some((page.meta.clone(), page.body.clone(), page.extra.clone()));
    }
    let newest = state
        .snapshots
        .values()
        .filter(|snapshot| snapshot.page == gone)
        .max_by_key(|snapshot| (snapshot.taken, snapshot.id));
    newest.map(|it| (it.meta.clone(), it.body.clone(), Extra::new()))
}

/// Stores the rescue `page`, counted as a conflict copy to review.
fn keep(cx: &mut Ctx<'_>, page: Page) -> Result<Saved, ApiError> {
    let to = page.id;
    cx.put_page(page)?;
    cx.state.copies.push(to);
    Ok(Saved {
        words: cx.state.derived.words(to),
        updated: cx.now,
        moved_to: Some(to),
    })
}
