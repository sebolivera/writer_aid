//! The demo's relationships: pairs of fixture keys turned into relationships with stable ids.

use serde::Deserialize;
use wa_api::ApiError;
use wa_domain::{Extra, Relation, Timestamp};

use super::fixture::FIXTURE;
use super::{demo_page_id, stable_id};

#[derive(Deserialize)]
struct Fixture {
    relations: Vec<Entry>,
}

#[derive(Deserialize)]
struct Entry {
    key: String,
    from: String,
    to: String,
    label: String,
    back: String,
    note: String,
}

/// Every relationship of the fixture, made at `now`.
pub(super) fn build(now: Timestamp) -> Result<Vec<Relation>, ApiError> {
    let fixture: Fixture = serde_json::from_str(FIXTURE)
        .map_err(|_err| ApiError::Invalid("demo fixture: bad relationships".to_owned()))?;
    Ok(fixture
        .relations
        .into_iter()
        .map(|entry| Relation {
            id: stable_id(&format!("relation:{}", entry.key)),
            from: demo_page_id(&entry.from),
            to: demo_page_id(&entry.to),
            label: entry.label,
            back: entry.back,
            note: entry.note,
            start: None,
            end: None,
            conflict: false,
            created: now,
            updated: now,
            extra: Extra::new(),
        })
        .collect())
}
