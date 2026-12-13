//! Tests through [`Workspace::handle`]: JSON in, JSON out.

mod backlinks;
mod backup;
mod backup_edges;
mod backup_meta_gen;
mod backup_meta_props;
mod backup_props;
mod continuity;
mod continuity_perf;
mod continuity_relations;
#[cfg(feature = "demo")]
mod demo;
mod dictionary;
mod edit;
mod find;
mod history;
mod hooks;
mod inbox;
mod marks;
mod marks_purge;
mod mentions;
mod mentions_perf;
mod organize;
mod pages;
mod peek;
mod perf;
mod progress;
mod props;
mod purge_snapshots;
mod relations;
mod relations_edges;
mod stale;
mod story;
mod story_versions;
mod ties;

use serde_json::{Value, json};
use wa_api::{ApiError, EditableMeta, Request};
use wa_domain::{DeviceId, PageId, Timestamp};

use crate::{MemoryStore, Workspace};

/// 2026-11-26T10:00:00Z, a Thursday.
const NOW: Timestamp = Timestamp::from_millis(1_795_687_200_000);
/// One day in milliseconds.
const DAY: i64 = 86_400_000;

type Ws = Workspace<MemoryStore>;

fn me() -> DeviceId {
    DeviceId::from_bytes([7; 16])
}

/// A new vault: starter templates and "My Book" › "Chapter 1" › "Scene 1".
fn fresh() -> Ws {
    Workspace::create_new(me(), "Desktop".to_owned(), MemoryStore::default(), NOW).unwrap()
}

/// What the next unlock would see: a workspace reopened from the store.
fn reopened(ws: &Ws) -> Ws {
    Workspace::open(
        ws.store().loaded(),
        me(),
        "Desktop".to_owned(),
        MemoryStore::default(),
    )
}

fn at(offset_millis: i64) -> Timestamp {
    Timestamp::from_millis(NOW.millis() + offset_millis)
}

/// Sends a call by name with JSON arguments, at `now`.
fn call_at(ws: &mut Ws, name: &str, args: Value, now: Timestamp) -> Result<Value, ApiError> {
    ws.handle(
        &Request {
            name: name.to_owned(),
            args,
        },
        now,
    )
}

/// Sends a call at [`NOW`].
fn call(ws: &mut Ws, name: &str, args: Value) -> Result<Value, ApiError> {
    call_at(ws, name, args, NOW)
}

/// Sends a call at [`NOW`], expecting success.
fn ok(ws: &mut Ws, name: &str, args: Value) -> Value {
    call(ws, name, args).unwrap()
}

/// The page titled `title`.
fn pid(ws: &Ws, title: &str) -> PageId {
    ws.state
        .pages
        .values()
        .find(|page| page.meta.title == title)
        .map(|page| page.id)
        .unwrap()
}

/// The page titled `title`, as JSON.
fn id_of(ws: &Ws, title: &str) -> Value {
    json!(pid(ws, title))
}

/// Creates a page and answers its id as JSON.
fn create(ws: &mut Ws, kind: &str, title: &str, parent: &Value) -> Value {
    let args = json!({"kind": kind, "title": title, "parent": parent, "after": null});
    ok(ws, "page.create", args)
}

/// The arguments of a save by a writer who has seen the page as it is now.
fn seen(ws: &Ws, mut args: Value) -> Value {
    let id: PageId = serde_json::from_value(args["id"].clone()).unwrap();
    let page = &ws.state.pages[&id];
    args["base"] = if args.get("body").is_some() {
        json!(page.body)
    } else {
        json!(EditableMeta::of(&page.meta))
    };
    args
}

/// Replaces a page's body.
fn write(ws: &mut Ws, id: &Value, body: &str) -> Value {
    let args = seen(ws, json!({"id": id, "body": body}));
    ok(ws, "page.save_text", args)
}

/// Replaces a page's title, aliases and sheet fields; status, synopsis and tags go blank.
fn set_meta(ws: &mut Ws, id: &Value, title: &str, aliases: &[&str], fields: &Value) -> Value {
    let meta = json!({"title": title, "status": null, "synopsis": "", "tags": [],
        "aliases": aliases, "fields": fields});
    let args = seen(ws, json!({"id": id, "meta": meta}));
    ok(ws, "page.save_details", args)
}

/// Titles along a list of tree nodes or summaries.
fn titles(nodes: &Value, key: &str) -> Vec<String> {
    nodes
        .as_array()
        .unwrap()
        .iter()
        .map(|node| {
            let page = if key.is_empty() { node } else { &node[key] };
            page["title"].as_str().unwrap().to_owned()
        })
        .collect()
}
