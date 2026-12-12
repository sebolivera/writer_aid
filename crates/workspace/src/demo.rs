//! The synthetic demo world (feature `demo`): `fixtures/demo/demo.json` with stable ids.

mod fixture;
mod marks;
mod relations;

use wa_api::ApiError;
use wa_domain::{DeviceId, DeviceState, Id, Page, PageId, Relation, Timestamp};

use crate::ctx::Ctx;

/// Hashed in front of every key, so demo ids never collide with other stable ids.
const PREFIX: &str = "writer-aid-demo:";
const FNV_OFFSET: u128 = 0x6C62_272E_07BB_0142_62B8_2175_6295_C58D;
const FNV_PRIME: u128 = 0x0000_0000_0100_0000_0000_0000_0000_013B;

/// Stable id of a demo page from its fixture key, such as `s_arrival`.
///
/// Starter templates use `template:<kind>` and inbox captures `inbox:<n>` (from 0).
/// Pages created later in a demo session get random ids.
pub fn demo_page_id(key: &str) -> PageId {
    stable_id(key)
}

/// 128-bit FNV-1a of the prefixed key: the same key always gives the same id.
fn stable_id<K>(key: &str) -> Id<K> {
    let mut hash = FNV_OFFSET;
    for byte in PREFIX.bytes().chain(key.bytes()) {
        hash ^= u128::from(byte);
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    Id::from_bytes(hash.to_be_bytes())
}

/// The demo world, ready to be written.
pub(crate) struct Demo {
    /// This device: the first device named in the fixture's stats.
    pub(crate) me: DeviceId,
    /// Its name.
    pub(crate) name: String,
    /// Templates, fixture pages and inbox captures.
    pub(crate) pages: Vec<Page>,
    /// This device's state and the second, fake device's.
    pub(crate) devices: Vec<DeviceState>,
    /// Relationships between the characters.
    pub(crate) relations: Vec<Relation>,
}

/// Builds the demo world as it stands at `now`.
pub(crate) fn build(now: Timestamp) -> Result<Demo, ApiError> {
    let mut demo = fixture::build(now)?;
    demo.relations = relations::build(now)?;
    Ok(demo)
}

/// Writes every demo page, mark, device state and relationship through the store.
pub(crate) fn write(cx: &mut Ctx<'_>, demo: Demo) -> Result<(), ApiError> {
    marks::write(cx, &demo.pages)?;
    for page in demo.pages {
        cx.put_page(page)?;
    }
    for device in demo.devices {
        cx.put_device(device)?;
    }
    for relation in demo.relations {
        cx.put_relation(relation)?;
    }
    Ok(())
}
