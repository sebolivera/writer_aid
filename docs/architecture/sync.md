# Sync

Each device keeps an encrypted working copy of the vault. `wa_sync::sync_once` brings it in
line with one **remote** in a round: a three-way compare of the local file (SHA-256), the
remote revision and the **base** recorded in `SyncState` when both sides last agreed.
Every file has one writer except pages, relationships ([ADR 0018](../adr/0018-relationship-records.md)), marks ([ADR 0019](../adr/0019-reading-marks.md)) and snapshot tombstones, so real conflicts are those edited on two devices (the story calendar is a page: [ADR 0017](../adr/0017-story-dates-and-calendar.md)). Code: [`crates/sync`](../../crates/sync/AGENTS.md). The vault sits in the place's format folder `v2/` (`Versioned`, [ADR 0014](../adr/0014-vault-format-2.md)); nothing outside it is used or changed.

**A missing file is never proof of a deletion** ([ADR 0012](../adr/0012-missing-is-not-deleted.md)):
the app deletes no vault file but the old folder of a re-key, on the writer's explicit
request once every device followed ([ADR 0020](../adr/0020-passphrase-change-and-rekey.md)); a purged page and its snapshots become tombstones, changed files ([ADR 0016](../adr/0016-snapshot-tombstones.md)).
**Text is replaced without a copy only with proof** that the new version is built on it,
by [lineage](../adr/0013-page-lineage.md), never by clocks or the base.

## One round

```mermaid
sequenceDiagram
    participant E as sync_once
    participant L as Working copy
    participant R as Remote
    participant K as ConflictSink (app)
    E->>L: hash every synced file
    E->>R: list(), get(vault.json)
    E->>K: check(header bytes), else stop: nothing changed
    E->>R: first what one side lacks: put(Absent) or get()
    loop every object that changed on either side
        E->>R: get() theirs
        E->>K: check, inspect, relation (lineage)
        E->>K: keep(the version that loses): an object on disk
        E->>L: install theirs, or put(ours, Rev) once that copy is on R
    end
    E->>E: conflict files of sync tools
    E->>R: get(vault.json) again if anything moved, check, settle it
```

"On R": downloaded again and equal to ours. The writer can act during that call, so the copy
and our file are checked again. A round that kept a copy runs again (up to 4 passes) to upload
it. Paths that changed since the scan, or whose `put` conflicts, wait (`skipped`), as do
paths not reached in `ROUND_LIMIT` (10 min). Files a side cannot read or write, or damaged
there, are never taken as missing and named once in `failed` (vault path; shown on `/sync`);
conflict files of such a file, and a version whose copy cannot be checked, wait.
**Crash safety:** the base is saved after every step. Copies are fsynced before
replacements, and their presence is checked afresh each round.

## Decision table (`engine/plan.rs`)

A file only one side has is copied to the other, whatever the base says. If both sides have
the object and one changed, theirs is always fetched, even just to upload ours:

| Ours | Theirs | Proven: theirs on ours | Proven: ours on theirs | Not proven |
|---|---|---|---|---|
| live | live | theirs | ours | untouched: keep ours, take theirs; edited: keep theirs, send ours |
| live | tombstone | theirs | keep ours, take theirs | keep ours, take theirs |
| tombstone | live | keep theirs, send ours | ours | keep theirs, send ours |

Same content, or two tombstones: no copy; untouched takes theirs, edited sends ours.
Damaged ours: keep it, take theirs. Damaged theirs: untouched waits (in `failed`), edited
keeps it and sends ours. Another device's state file counts as untouched. Without the key, or if the app
does not understand a record, both wait; an unopened join sets ours aside and takes theirs.

A copy counts while its text and details are the kept ones (not place, times, trash or the
tag `conflict`). **Editing or purging one is safe**: a new one is made while any device still
holds its version in place. Once none does, a purge is final.

A copy is a page tagged `conflict` (for a device's state, only a differing "what happens
next?" text; word counts are not kept), for a relationship one flagged `conflict`, for a mark another mark. What cannot be read, or has no key yet, is set aside
encrypted in `local/conflicts/` and imported after unlocking, unless the vault's version is
built on it. A file goes only after that; unreadable ones stay (`sync.unreadable_versions`).

## `vault.json`

| Situation | What happens |
|---|---|
| Missing on the remote | The round stops first (`Vanished`): wiped, unmounted or replaced. Only an empty location connected on purpose may start (`RemoteConfig::fresh`, cleared by the first good round); ours goes up **first**, before any object. To upload again: disconnect, then connect |
| Another format's in the place (root or `vN/`) | Never used or changed; `SyncStatus.other_versions` tells the writer. A join there alone is refused |
| Missing or damaged here | Restored from the remote, unless objects here name another vault |
| Other vault id, key check or profile, or malformed | Refused, ours stays. The round is bound to one vault id, and every object must name it |
| Changed on one side | That change travels |
| Changed on both sides | Format 2: keyslots merged, **both passphrases work** until the next change. Format 3: the join (retired slots stay out); a header that lost known slots or retired ids, ours unedited, is answered with the join |

## Conflict files of sync tools

Syncthing (`x.sync-conflict-…`) and Dropbox desktop (`x (… conflicted copy …).wa`) files are
the only remote files ever deleted, once the remote holds their content elsewhere. Those of
`vault.json`, another vault or a failed file, and any that need the key, are left alone.

## Connecting, joining and relinking

| Rule | Why |
|---|---|
| A device without a vault needs a valid remote one; its header comes last | Nothing is saved from an empty or wrong place |
| `vault.create` is refused with a remote set or objects here | Two vaults never mix |
| `local/joining` marks objects that are only downloads; removed before a vault opens | Without a key they may give way, and are kept aside |
| The base survives relinking only if app key **and** Dropbox account id match | They name one App folder. Otherwise it starts empty; lineage still prevents needless copies |
| A sign-in (no token) lives 10 minutes in RAM, through locks | Opening the browser locks a phone. Finishing needs an unlocked vault, except in a join |
| A re-keyed place (the `moved` stub, or a `v3/vault.json` claiming this vault): rounds stop and change nothing; the writer is told; the new passphrase follows | One key per folder; an unfinished re-key (no `v3/vault.json`) is invisible |

## What is not guaranteed

- **Last copies.** Sync cannot bring back text whose last copy is deleted or damaged, or
  edits that never left a lost device. Keep backups.
- **Other app versions.** A format 1 build still acts on its own files at the place root; it never touched `v2/` ([evidence](../guides/change-the-vault-format.md#why-each-format-has-its-own-folder)).
- **Copied memory.** Two copies of a running session (a VM snapshot) share chains.
- **Other programs.** If one changes or deletes vault files while the app is open, the app
  can save over the change, or load an older remote version over text only it holds.
  `FolderRemote` checks, then writes or deletes: another tool can slip in between. A drive
  unplugged mid-round can leave ciphertext in its empty mount point.
- **Editor and forms.** Edits not saved yet live in RAM only. A save to a page purged elsewhere
  goes into one new page tagged `conflict`; a stale save can leave two. A value changed on both
  sides (a whole tag list too) stays ours; theirs is in the copy. A snapshot restore may
  replace synced text nobody saw, and keeps it only in a snapshot.
- **Purges.** Once every copy of a tombstone is gone, a stale page can come back. Builds 0.3.0 and older keep a purged page's snapshots, and never see relationships or marks. **Copies** can change on the remote between our check and our write.
- **Headers.** Whoever can write to the remote can replace keyslots, and putting back only
  an old `vault.json` can revert a passphrase; the 24 words still work. A location swapped
  after the last check can receive uploads. A same-vault clone there looks genuine.
- **Damage.** Without the key, only the envelope's plain header is checked.

## Remotes

| Remote | Revision | Conditional writes | Use |
|---|---|---|---|
| `FolderRemote` | SHA-256 of the content | checked just before writing; a missing root is never created; lists only `v2/` and its layout folders; at the root it only looks for other formats' headers (never read, no link followed; one it cannot look at counts as there) | Syncthing, Dropbox-desktop folder |
| `MemoryRemote` | counter, new on every write | exact | tests here and in other crates; `Fault` injection |
| `DropboxRemote` | Dropbox `rev` | `files/upload` `add` or `update(rev)`, `strict_conflict`; `delete_v2` `parent_rev` | Dropbox App folder over HTTPS |

Dropbox paths are App-folder relative (`/v2/pages/x.wa`). It lists `/v2` (`files/list_folder`,
recursive, `/continue`) and the App folder's top (not recursive), and looks for other formats'
headers with `files/get_metadata` (only `not_found` or a folder is absent; `restricted_content` or any refusal lists it unreadable); `files/download` gives metadata in `Dropbox-API-Result`.
Mapping: 409 `conflict` → `Conflict`, 409 `not_found` → `NotFound`, 401 → refresh the access
token once, then `Auth`; 403 → `Auth`; 429, 5xx, network → `Offline`; any other refused
download → `Unreadable` (that file only, with a `reason`), as is a listed file without `rev`.
Sign-in is `OAuth2` PKCE without a client secret: `Pkce::new`, `authorize_url` (no redirect,
Dropbox shows a code), `exchange_code`, later `refresh` ([setup](../guides/dropbox-setup.md)). Refresh uses the App key saved with the connection.

## Add a remote (WebDAV, Koofr, S3)

1. Add `crates/sync/src/<name>.rs` implementing `Remote`; put request and reply shapes in
   `<name>/api.rs`. Re-export it in `lib.rs`.
2. Pick a revision that changes on every write: WebDAV `ETag`, S3 `ETag` or version id.
3. Map `Expect`: `Absent` is create-only (`If-None-Match: *`), `Rev(r)` is `If-Match: r`;
   delete with `If-Match`. Without server support, document the race as `FolderRemote` does.
4. `list` returns every file of `v2/` as `/`-separated place paths, layout folders included
   (WebDAV: `PROPFIND` `Depth: 1` on each); unreadable ones as `RemoteEntry::unreadable`.
   Elsewhere it only looks for the headers `other_header` names; it never reads them.
5. Map errors: 412 or 409 → `Conflict`, 404 → `NotFound`, 401 or 403 → `Auth`, 429, 5xx or
   network → `Offline`, refused download → `Unreadable`, else `Protocol`; no bodies but a
   400's first words, letters, digits and a few signs only (`api::said`).
6. Send HTTP through `Http` (tests stay offline); for GET, PUT or PROPFIND extend it, not `ureq`.
7. Test with a fake server: `testkit::contract(&mut Versioned::new(remote))`, plus a two-device
   `sync_once` test like `dropbox/tests.rs`; never a real account. Add a row to the table above.
