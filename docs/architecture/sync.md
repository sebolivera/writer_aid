# Sync

Each device keeps an encrypted working copy of the vault. `wa_sync::sync_once` brings it in
line with one **remote** in a round: a three-way compare of the local file (SHA-256), the
remote revision and the **base** recorded in `SyncState` when both sides last agreed.
Every file has one writer except pages, so real conflicts are pages edited on two devices
while offline. Code: [`crates/sync`](../../crates/sync/AGENTS.md).

## One round

```mermaid
sequenceDiagram
    participant A as wa-app sync loop
    participant E as sync_once
    participant L as Working copy
    participant R as Remote
    participant K as ConflictSink
    participant S as SyncState
    A->>E: sync_once(root, remote, state, sink)
    E->>L: hash every synced file
    E->>R: list()
    loop every path in local, remote or base
        alt only local changed
            E->>R: put(ours, Expect) or delete(rev)
        else only remote changed
            E->>R: get()
            E->>L: write_atomic or remove
        else both changed, contents differ
            E->>R: get() theirs
            E->>K: on_conflict(path, theirs)
            E->>R: put(ours, Expect::Rev(theirs))
        end
        E->>S: save base (write_atomic)
    end
    loop every sync-tool conflict file
        E->>R: get()
        E->>K: on_conflict(original path, copy)
        E->>R: delete(copy, rev)
    end
    E-->>A: SyncReport
```

Before replacing or deleting a local file the engine reads it again; if it changed since
the scan, the path is skipped and handled next round.

## Decision table

L, R: local hash and remote revision compared with the base. "edited" includes "created".

| Local | Remote | Action | Report |
|---|---|---|---|
| same | same | nothing | |
| edited | same | `put` with `Expect::Rev(base)` or `Expect::Absent` | `uploaded` |
| deleted | same | `delete(rev)` | `deleted_remote` |
| same | edited | `get`, write locally | `downloaded` |
| same | deleted | remove locally | `deleted_local` |
| deleted | deleted | forget the base | |
| deleted | edited | keep the remote version: download | `downloaded` |
| edited | deleted | keep ours: re-upload with `Expect::Absent` | `uploaded` |
| edited | edited, same bytes | new base, no transfer | |
| edited | edited, different | sink gets theirs, then `put` ours with `Expect::Rev` | `conflicts`, `uploaded` |
| `vault.json` edited | edited, different | remote wins, local overwritten, sink untouched | `downloaded`, `header_overwritten` |

A `Conflict` from `put` or `delete` (the remote moved since `list`) skips the path; the next
round retries it (`skipped`). Any other remote error aborts the round.

## Conflict files of sync tools

Syncthing (`x.sync-conflict-<date>-<time>-<device>.wa`) and Dropbox desktop
(`x (conflicted copy).wa`, `x (Ann's conflicted copy 2026-01-02).wa`) leave copies next to
the file they shadow. When the original is a synced page, the copy goes to the sink as
theirs for that page and is then deleted from the remote. Copies equal to the local file
are just deleted; copies of `vault.json` are left alone for a human to inspect.

## Crash safety

- The base is saved after every completed step, so a round can stop anywhere.
- A crash between a remote write and the save looks, next round, like "both edited, same
  bytes": the base moves on without a second transfer or a false conflict.
- A version handed to the sink is recorded (`handed`), so a retried upload never makes a
  second conflict copy of the same remote revision.
- Local writes use `write_atomic`; a reader never sees half a file.

## Remotes

| Remote | Revision | Conditional writes | Use |
|---|---|---|---|
| `FolderRemote` | SHA-256 of the content | checked just before writing (not atomic against other tools) | Syncthing, Dropbox-desktop folder |
| `MemoryRemote` | counter, new on every write | exact | tests here and in other crates; `Fault` injection |
| `DropboxRemote` | Dropbox `rev` | `files/upload` `add` or `update(rev)`, `strict_conflict`; `delete_v2` `parent_rev` | Dropbox App folder over HTTPS |

Dropbox paths are App-folder relative (`/pages/x.wa`). Listing uses `files/list_folder`
(recursive) and `/continue`; `files/download` returns metadata in `Dropbox-API-Result`.
Mapping: 409 `conflict` → `Conflict`, 409 `not_found` → `NotFound`, 401 → refresh the access
token once, then `Auth`; 403 → `Auth`; 429, 5xx and network errors → `Offline`.
Sign-in is `OAuth2` PKCE without a client secret: `Pkce::new`, `authorize_url` (no
redirect, Dropbox shows a code), `exchange_code`, later `refresh`. Setup:
[Dropbox guide](../guides/dropbox-setup.md).

## Add a remote (WebDAV, Koofr, S3)

1. Add `crates/sync/src/<name>.rs` implementing `Remote`; put request and reply shapes in
   `<name>/api.rs`. Re-export it in `lib.rs`.
2. Pick a revision that changes on every write: WebDAV `ETag`, S3 `ETag` or version id.
3. Map `Expect`: `Absent` is create-only (`If-None-Match: *`), `Rev(r)` is `If-Match: r`;
   delete with `If-Match`. Without server support, document the race as `FolderRemote` does.
4. `list` returns every file under the vault root as `/`-separated vault paths, layout
   folders included (WebDAV: `PROPFIND` with `Depth: 1` on the root and each folder).
5. Map errors: 412 or 409 → `Conflict`, 404 → `NotFound`, 401 or 403 → `Auth`,
   429, 5xx or network → `Offline`, anything else → `Protocol`. Never put a body in a message.
6. Send HTTP through `Http` so tests stay offline. It only POSTs today: add a method
   argument (GET, PUT, DELETE, PROPFIND) there rather than calling `ureq` directly.
7. Test with an in-process fake server: `testkit::contract(&mut remote)`, plus a two-device
   `sync_once` test like `dropbox/tests.rs`. Never use a real account in tests.
8. Add a row to the table above and to the crate's `AGENTS.md`.
