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
    H -- "writes" --> C["Ctx: put_page, purge, put_snapshot, put_device"]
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
| `Workspace::handle(request, now)` | Answer one call (27 names, see `dispatch.rs`) |
| `add_conflict_copy(theirs, now)` | Sync conflict: their version as a new page after ours, tagged `conflict` |
| `apply_page`, `apply_snapshot`, `apply_device` | Sync already stored a newer file: update memory only |
| `store()`, `store_mut()` | The store (pending counts live there) |
| `Store`, `StoreError`, `MemoryStore`, `Loaded` | The storage port and its in-memory version |

## Layout

| File | Role |
|---|---|
| `workspace.rs` | `Workspace`, `Loaded`; the single inherent `impl` |
| `dispatch.rs` | Call name → handler; decode args, encode reply |
| `calls/*.rs` | Handlers, one file per `wa-api` family (`pages/wiki.rs` for the wiki) |
| `ctx.rs` | `Ctx`: store first, then memory |
| `state.rs`, `state/derived.rs` | Pages, snapshots, devices, index; words, links, titles, kinds |
| `tree.rs`, `backlinks.rs`, `text.rs` | Ranks and the binder; backlink context; text helpers |
| `seed.rs`, `demo.rs`, `demo/fixture.rs`, `hooks.rs` | New vault, demo world, conflict copies |

## Rules and semantics

- One inherent `impl` per type (lint): logic lives in free functions taking `&State` or `&mut Ctx`.
- Errors carry fixed messages only. `Debug` of `Workspace`, `Loaded`, `MemoryStore` shows counts.
- Kind behavior: its template (first live by id, as `wa_domain::template_for`), else the built-in key, else note.
- Binder: live manuscript pages by parent and rank; top-level pages first, then pages whose
  parent is missing, trashed or not manuscript; a sync cycle is cut, never hidden.
- Trash marks a page and its descendants with one time; restore brings back those trashed
  with it; purge (trashed pages only) leaves tombstones for it and its trashed descendants.
- Words today: gains from `page.save_body` on this device, on the day given by the UTC offset
  of the first `stats.week` after unlock (fixed until lock; UTC before it). Other calls never count words.
- `page.save_body` with `base` (`SaveBodySince`): if sync replaced the page after `base`, the
  synced version becomes a conflict copy first, then the editor's text is saved. `State::synced`
  marks pages whose current version came from sync, so local meta saves are never conflicts.
- Ties: siblings sharing a rank (left by sync) are re-ranked by `tree::untie` before a page is
  placed after/before one of them (`page.create`, `page.move`, conflict copies); `ties.rs` tests it.
- An empty `bridge.set` hides older notes from other devices.

## Tests

`src/tests/<family>.rs` send JSON and check JSON for every call; `props.rs` runs random
create/move/trash/restore sequences (acyclic, sibling order, binder complete); `demo.rs`
snapshots the demo binder with insta; `perf.rs` is ignored: run
`cargo test -p wa-workspace --release --locked -- --ignored --nocapture`
(1,000 pages: `page.get` about 30 µs, a hub with 999 backlinks about 6 ms).
Snapshot changes: `INSTA_UPDATE=always cargo test -p wa-workspace --all-features --locked`, then review the diff.
