# wa-workspace — the service layer

Answers every content call of `wa-api` over the decrypted vault held in RAM. The Tauri
app uses it over the real (encrypted) store; the UI's browser demo uses it with
`MemoryStore` and the `demo` feature. It never reads a clock or the disk: callers pass
`now`, and every change leaves through the `Store` at once (one file per change).

## How `handle` answers a call

```mermaid
flowchart TD
    R["Request: name + JSON args"] --> D{"dispatch.rs: match Call::NAME"}
    D -- "session, sync, settings, export.to_folder" --> U["ApiError::UnknownCall: the app answers"]
    D -- "content call" --> A["decode_args into the typed call"]
    A -- "bad JSON" --> I["ApiError::Invalid"]
    A --> H["handler in calls/family.rs"]
    H -- "reads" --> S["State: pages, search index, derived data"]
    H -- "writes" --> C["Ctx: put_page, purge, purge_snapshots, put_snapshot, put_device"]
    C --> ST["Store: encrypt + write one file"]
    ST -- "error" --> E["ApiError::Storage, memory unchanged"]
    ST -- "ok" --> M["State::commit: pages, index, backlinks, titles, words"]
    S --> J["encode_reply"]
    M --> J
    J --> V["Ok: JSON reply"]
```

## Public API

| Item | What |
|---|---|
| `Workspace::open(loaded, me, device_name, store)` | Unlock: index what the vault held (`Loaded`) |
| `Workspace::create_new(me, device_name, store, now)` | New vault: starter templates, "My Book" › "Chapter 1" › "Scene 1" |
| `Workspace::demo(store, now)`, `demo_page_id(key)` | Feature `demo`: `fixtures/demo/demo.json` with stable FNV-1a ids |
| `Workspace::handle(request, now)` | Answer one call (56 names, see `dispatch.rs`) |
| `add_conflict_copy(id, version, now)` | Keeps a version as page `id` after the original, tagged `conflict`; false if `id` was ever used |
| `is_copy_of`, `take_copies()` | Whether a copy still holds a version; copies made by saves |
| `bury(id, now)` | Writes the tombstone again for a purged page that came back |
| `apply_page`, `apply_snapshot`, `apply_device` | Sync already stored a newer file: update memory only (`apply_snapshot` takes a `SnapshotRecord`) |
| `devices()` → `Devices`: `note_seen`, `lock_due`, `answer_lock`, `list`, `set_vault`, `set_old_waiting` | Before a round: refresh this device's `build`/`seen`/`vault` (hourly, or once the vault changed; never creates the file); after a re-key, who followed and the late writes; the request to lock it has not answered; answer it in its own file ([ADR 0020](../../docs/adr/0020-passphrase-change-and-rekey.md)) |
| `forget_snapshot(id)` | A snapshot file can no longer be read: drop it from memory, write nothing |
| `purge_leftover_snapshots(now)` | Markers for snapshots of purged pages that arrived later or a failed write left ([ADR 0016](../../docs/adr/0016-snapshot-tombstones.md)) |
| `relations()` → `Relations` | `apply`, `forget`, `get`, `add_copy` (flagged `conflict`), `flagged` (open copies), `bury`, `sweep` (markers for relationships of purged pages, never for flagged copies; [ADR 0018](../../docs/adr/0018-relationship-records.md)) |
| `marks()` → `Marks` | `apply`, `forget`, `add_copy` (another mark, false if its id was used), `bury`, `open_conflicts`, `sweep` (markers for marks of purged pages; one changed after the purge is kept as a conflict; [ADR 0019](../../docs/adr/0019-reading-marks.md)) |
| `store()`, `store_mut()` | The store (pending counts live there) |
| `Store`, `StoreError`, `MemoryStore`, `Loaded` | The storage port and its in-memory version |

## Layout

| File | Role |
|---|---|
| `workspace.rs` | `Workspace`, `Loaded`; the single inherent `impl` |
| `dispatch.rs` | Call name → handler; decode args, encode reply |
| `calls/*.rs` | Handlers, one file per `wa-api` family (`pages/wiki.rs` for the wiki; `backup.rs`: `export.backup`, `import.files`; `backup/marks.rs` their reading marks) |
| `ctx.rs` | `Ctx`: store first, then memory; `update_device` stamps `build` and `seen` |
| `devices.rs` | `devices.list`, `devices.lock_others`, and the methods above; writes only this device's file |
| `state.rs`, `state/derived.rs` | Pages, snapshots, devices, index; words, links, titles, kinds |
| `tree.rs`, `backlinks.rs`, `text.rs` | Ranks and the binder; backlink context and `excerpt`; text helpers |
| `calls/mentions.rs`, `calls/names.rs` | Appearances and linking mentions; the name harvester (manuscript bodies only, names of live pages known) |
| `seed.rs`, `demo.rs`, `demo/fixture.rs`, `demo/relations.rs`, `demo/marks.rs`, `hooks.rs` | New vault, demo world (with relationships and marks), conflict copies |
| `calls/continuity.rs` + `continuity/` | `continuity.list`: `links`, `dates` (undated, out of order), `lives` (after death, before birth), `relations` |
| `relations.rs`, `calls/relations.rs` | `Relations` for the app around sync; the `relation.*` calls |
| `marks.rs`, `calls/marks.rs`, `calls/reading.rs` | `Marks` for the app around sync; `mark.*` (never change the text); `read.pages` in binder order, `mark.list` (the queue, detached marks included) |

## Rules and semantics

- One inherent `impl` per type (lint): logic lives in free functions taking `&State` or `&mut Ctx`.
- Errors carry fixed messages only. `Debug` of `Workspace`, `Loaded`, `MemoryStore` shows counts.
- Kind behavior: its template (first live by id, as `wa_domain::template_for`), else the built-in key, else note.
- Binder: live manuscript pages by parent and rank; top-level pages first, then pages whose
  parent is missing, trashed or not manuscript; a sync cycle is cut, never hidden.
- Trash marks a page and its descendants with one time; restore brings back those trashed
  with it; purge (trashed pages only) leaves tombstones for it and its trashed descendants,
  and replaces each of their snapshots and marks by a marker (`put_snapshot_tombstone`, `put_mark`). A marker
  that fails never fails the purge or blocks other markers: the sweep writes it later.
  The same goes for its relationships (`Store::put_relation_tombstone`). Relationships with
  a page in the trash are hidden, not changed; removing one writes its marker.
- Words today: gains from `page.save_text` on this device, on the day given by the UTC offset
  of the first `stats.week` after unlock (fixed until lock; UTC before it). Other calls never count words.
- A save to a page that is gone here (purged elsewhere, unreadable, unknown) is stored at once
  in one new page tagged `conflict` (`calls/pages/rescue.rs`), answered as `Saved.moved_to`;
  later saves to it land there by the usual rules, after a lock too: its id is derived from
  the gone page, this device and a counter, so nothing has to remember it.
- `page.save_text`: unless the page holds exactly `base`, it becomes a conflict copy first, and
  the save goes through `put_unrelated` (no lineage parent). `page.save_details` changes only
  what differs from `base`, per value and sheet field; a value changed on both sides does the
  same. No clocks, nothing remembered. `is_copy_of` says when a copy counts; retries reuse it.
- Ties: siblings sharing a rank (left by sync) are re-ranked by `tree::untie` before a page is
  placed after/before one of them (`page.create`, `page.move`, conflict copies); `ties.rs` tests it.
- Story time (`calls/story.rs`, `story/timeline.rs`, `story/lens.rs`): the calendar in use is the live
  calendar page not tagged `conflict`, oldest `created`, then lowest id; imports and restores are
  tagged (`demote`); only `calendar.use` switches it, keeping the replaced one.
  `calendar.set` makes that page on first save and keeps a calendar it was not edited from
  as a copy. Timeline: binder pages with a date by start, untimed first, then binder order;
  undated scenes after. The lens ages only bible pages the page links to.
- Spelling dictionary (`calls/dictionary.rs`): words on live pages of kind `dictionary`, read
  as a union of all of them less words older than the newest Clear stamp (`dictionary/list.rs`);
  `add` writes the oldest non-copy, made on first add; `clear` stamps it and trashes copies.
  `is_hidden_kind` pages skip the index and `Derived`, and the wiki and loose ends filter them.
- Continuity (`continuity.list`, read-only, in memory): links in live pages but templates and
  conflict copies; scenes are binder pages of kind `scene`. Undated only once a scene is dated.
  Out of order compares with the last dated scene not tagged `flashback` (any case); same day
  only when both have a time. A character's date runs birth → death (`end`); scenes are matched
  as `page.appearances` does, each scanned once for the characters outside their lives.
  Relationships: same page, or one end trashed or gone (both gone: none). Keys are ids only.
- An empty `bridge.set` hides older notes from other devices.
- `import.files` never changes an existing page: new ids (same order as the old ones), top
  pages last under the parent (manuscript) or at the top level, templates for kinds the vault
  has are skipped and named, sheet links to unknown pages dropped, parents written first
  ([guide](../../docs/guides/plaintext-backup.md)). A missing, damaged or newer manifest is
  refused whole; a second template for one kind is skipped. `backup_meta_props.rs` round-trips
  every kind of metadata.

## Tests

`src/tests/<family>.rs` send JSON and check JSON for every call; `backup_props.rs` checks that
export, import into an empty vault and export again give the same files but the ids; `props.rs` runs random
create/move/trash/restore sequences (acyclic, sibling order, binder complete); `demo.rs`
snapshots the demo binder with insta; `perf.rs` is ignored: run
`cargo test -p wa-workspace --release --locked -- --ignored --nocapture`
(1,000 pages: `page.get` about 30 µs, a hub with 999 backlinks about 6 ms);
`continuity_perf.rs`: 150,000 words, 750 after-death findings, about 16 ms in release.
Snapshot changes: `INSTA_UPDATE=always cargo test -p wa-workspace --all-features --locked`, then review the diff.
