//! The demo fixture: pages keyed by name, turned into pages with stable ids.
//!
//! Keys become [`demo_page_id`]s, `[[#key]]` and `[[#key|label]]` become id links,
//! link fields `#key` become ids and `days_ago` becomes a day of `now`.

use std::collections::BTreeMap;

use serde::Deserialize;
use wa_api::ApiError;
use wa_domain::{
    BridgeNote, DeviceState, FieldKey, FieldValue, KindKey, Page, PageId, PageMeta, Rank, Status,
    StoryCalendar, StoryDate, Timestamp, builtin, link_markup, starter_templates,
};

use super::{Demo, demo_page_id, stable_id};
use crate::state::{blank_meta, kind_key, random_error};
use crate::text::capture_title;

pub(super) const FIXTURE: &str = include_str!("../../fixtures/demo/demo.json");
const MINUTE: i64 = 60_000;

#[derive(Deserialize)]
struct Fixture {
    pages: Vec<Entry>,
    stats: Vec<Stat>,
    bridge: Bridge,
    inbox: Vec<String>,
}

#[derive(Deserialize)]
struct Entry {
    key: String,
    kind: KindKey,
    title: String,
    parent: Option<String>,
    status: Option<Status>,
    synopsis: String,
    tags: Vec<String>,
    aliases: Vec<String>,
    fields: BTreeMap<FieldKey, Field>,
    body: String,
    #[serde(default)]
    story_date: Option<StoryDate>,
    #[serde(default)]
    calendar: Option<StoryCalendar>,
    /// In the trash since `now`.
    #[serde(default)]
    trashed: bool,
}

#[derive(Deserialize)]
#[serde(tag = "type", content = "value", rename_all = "snake_case")]
enum Field {
    Text(String),
    Number(i64),
    Choice(String),
    Link(String),
    Links(Vec<String>),
}

#[derive(Deserialize)]
struct Stat {
    device: String,
    days_ago: i32,
    words: u32,
}

#[derive(Deserialize)]
struct Bridge {
    text: String,
    page: Option<String>,
}

/// Last rank handed out under each parent.
type Ranks = BTreeMap<Option<PageId>, Rank>;

/// Templates, fixture pages, captures and device states as of `now`.
pub(super) fn build(now: Timestamp) -> Result<Demo, ApiError> {
    let fixture: Fixture = serde_json::from_str(FIXTURE).map_err(|err| {
        let at = format!("bad JSON at line {}, column {}", err.line(), err.column());
        bad(&at)
    })?;
    let mut pages = templates(now)?;
    let mut ranks = Ranks::new();
    if let Some(last) = pages.last() {
        ranks.insert(None, last.meta.rank.clone());
    }
    for entry in fixture.pages {
        pages.push(page(entry, &mut ranks, now)?);
    }
    for (n, text) in fixture.inbox.iter().enumerate() {
        pages.push(capture(n, text, &mut ranks, now)?);
    }
    let (name, devices) = devices(&fixture.stats, fixture.bridge, now);
    Ok(Demo {
        me: stable_id(&format!("device:{name}")),
        name,
        pages,
        devices,
        relations: Vec::new(),
    })
}

fn templates(now: Timestamp) -> Result<Vec<Page>, ApiError> {
    let mut pages = starter_templates(now).map_err(|err| random_error(&err))?;
    for page in &mut pages {
        if let Some(spec) = &page.meta.template {
            page.id = demo_page_id(&format!("template:{}", spec.kind));
        }
    }
    Ok(pages)
}

fn page(entry: Entry, ranks: &mut Ranks, now: Timestamp) -> Result<Page, ApiError> {
    let parent = entry.parent.as_deref().map(demo_page_id);
    let fields = entry
        .fields
        .into_iter()
        .map(|(key, field)| Ok((key, value(field)?)))
        .collect::<Result<_, ApiError>>()?;
    let meta = PageMeta {
        parent,
        rank: next_rank(ranks, parent),
        status: entry.status,
        synopsis: entry.synopsis,
        tags: entry.tags,
        aliases: entry.aliases,
        fields,
        story_date: entry.story_date,
        calendar: entry.calendar,
        trashed: entry.trashed.then_some(now),
        ..blank_meta(entry.kind, entry.title, now)
    };
    Ok(Page {
        id: demo_page_id(&entry.key),
        meta,
        body: links(&entry.body)?,
        extra: wa_domain::Extra::new(),
    })
}

fn capture(n: usize, text: &str, ranks: &mut Ranks, now: Timestamp) -> Result<Page, ApiError> {
    let title = capture_title(text).ok_or_else(|| bad("an inbox text is blank"))?;
    let minutes = i64::try_from(n).unwrap_or(i64::MAX).saturating_mul(MINUTE);
    let created = Timestamp::from_millis(now.millis().saturating_sub(minutes));
    let meta = PageMeta {
        rank: next_rank(ranks, None),
        created,
        updated: created,
        ..blank_meta(kind_key(builtin::CAPTURE)?, title, now)
    };
    Ok(Page {
        id: demo_page_id(&format!("inbox:{n}")),
        meta,
        body: text.to_owned(),
        extra: wa_domain::Extra::new(),
    })
}

/// This device (the first one named in the stats) and the others, with their days.
fn devices(stats: &[Stat], bridge: Bridge, now: Timestamp) -> (String, Vec<DeviceState>) {
    let name = stats
        .first()
        .map_or("Desktop", |stat| stat.device.as_str())
        .to_owned();
    let mut by_name: BTreeMap<String, DeviceState> = BTreeMap::new();
    by_name.insert(name.clone(), device(&name));
    for stat in stats {
        let owner = by_name
            .entry(stat.device.clone())
            .or_insert_with(|| device(&stat.device));
        let day = now.day(0).plus(stat.days_ago.saturating_neg());
        owner.days.insert(day, stat.words);
    }
    if let Some(mine) = by_name.get_mut(&name) {
        mine.bridge = Some(BridgeNote {
            text: bridge.text,
            written: now,
            page: bridge.page.as_deref().map(demo_page_id),
            extra: wa_domain::Extra::new(),
        });
    }
    for (index, device) in by_name.values_mut().enumerate() {
        device.build = Some(env!("CARGO_PKG_VERSION").to_owned());
        let hours = i64::try_from(index).unwrap_or(0).saturating_mul(2);
        let seen = now.millis().saturating_sub(hours.saturating_mul(3_600_000));
        device.seen = Some(Timestamp::from_millis(seen));
    }
    by_name.insert(OLDER.to_owned(), device(OLDER));
    (name, by_name.into_values().collect())
}

/// A device still on 0.4.1 or older: it never wrote its build.
const OLDER: &str = "Old tablet";

fn device(name: &str) -> DeviceState {
    DeviceState::new(stable_id(&format!("device:{name}")), name.to_owned())
}

fn next_rank(ranks: &mut Ranks, parent: Option<PageId>) -> Rank {
    let rank = Rank::between(ranks.get(&parent), None);
    ranks.insert(parent, rank.clone());
    rank
}

fn value(field: Field) -> Result<FieldValue, ApiError> {
    Ok(match field {
        Field::Text(text) => FieldValue::Text(text),
        Field::Number(number) => FieldValue::Number(number),
        Field::Choice(choice) => FieldValue::Choice(choice),
        Field::Link(key) => FieldValue::Link(reference(&key)?),
        Field::Links(keys) => FieldValue::Links(
            keys.iter()
                .map(|key| reference(key))
                .collect::<Result<_, _>>()?,
        ),
    })
}

fn reference(value: &str) -> Result<PageId, ApiError> {
    value
        .strip_prefix('#')
        .map(demo_page_id)
        .ok_or_else(|| bad("a link field value must start with #"))
}

/// `[[#key]]` and `[[#key|label]]` rewritten as id links.
fn links(body: &str) -> Result<String, ApiError> {
    let mut out = String::with_capacity(body.len());
    let mut rest = body;
    while let Some((before, after)) = rest.split_once("[[#") {
        let (inner, tail) = after
            .split_once("]]")
            .ok_or_else(|| bad("a link is not closed"))?;
        let (key, label) = inner
            .split_once('|')
            .map_or((inner, None), |(key, label)| (key, Some(label)));
        out.push_str(before);
        out.push_str(&link_markup(demo_page_id(key), label));
        rest = tail;
    }
    out.push_str(rest);
    Ok(out)
}

fn bad(reason: &str) -> ApiError {
    ApiError::Invalid(format!("demo fixture: {reason}"))
}
