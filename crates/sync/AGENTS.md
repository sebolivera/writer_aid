# wa-sync — sync engine and remotes

Mirrors one device's encrypted working copy to a **remote** and back. Only ciphertext moves:
the engine never decrypts, logs or returns file contents. How a round works, the decision
table and the recipe for a new remote: [sync architecture](../../docs/architecture/sync.md).

```mermaid
flowchart LR
    app["wa-app sync loop"] -->|"sync_once"| engine
    engine -->|"scan, write_atomic"| local[("working copy")]
    engine -->|"save after each step"| state[("SyncState JSON")]
    engine -->|"Remote trait"| remotes
    engine -->|"check, inspect, keep"| sink["ConflictSink (app: fence, key, copies)"]
    subgraph remotes
        folder["FolderRemote"]
        memory["MemoryRemote (tests)"]
        dropbox["DropboxRemote"] --> http["Http: UreqHttp or fake"]
    end
```

## Files

| File | What lives there |
|---|---|
| `engine.rs`, `engine/sink.rs` | `sync_once`/`sync_until` (`ROUND_LIMIT`), `SyncReport`, per-path dispatch; `ConflictSink`, `Content` |
| `engine/objects.rs` | Every path in order; a path that fails alone, or is past the deadline, waits |
| `lineage.rs`, `lineage/stamp.rs` | `Lineage`, `Dot`, `Relation`: proof of which version is built on which (ADR 0013) |
| `engine/plan.rs` | The table deciding between two versions |
| `engine/steps.rs`, `engine/merge.rs` | Transfers; objects both sides hold |
| `engine/header.rs`, `engine/shadow.rs` | `vault.json`, first and last; sync-tool conflict files |
| `layout.rs` | Which paths sync (`DIRS`); mapping `*.sync-conflict-*` / `(conflicted copy)` names back |
| `local.rs`, `state.rs` | Working-copy access; the persisted three-way base; `SyncState::unsent` (files not sent yet) |
| `remote.rs`, `error.rs` | `Remote`, `RemoteEntry`, `Expect`; `SyncError` (alias `RemoteError`, names files, never their folders) |
| `versioned.rs` | `Versioned`, `FORMAT_DIR`: the place seen through this format's folder `v2/`; `other_folder`/`other_header`: the one rule for other formats |
| `folder.rs`, `memory.rs` | Folder remote (SHA-256 revisions); in-memory remote with `Fault` injection |
| `http.rs` | `Http` trait, `HttpResponse`, `UreqHttp` (HTTPS only, timeouts, no gzip) |
| `dropbox.rs`, `dropbox/` | Dropbox remote, API shapes, PKCE sign-in, wiped and redacted tokens; `fake/` server for tests |
| `testkit.rs` | Test-only: recording sink, replica helper, the shared remote contract |

## Invariants

- **A missing file is never a deletion** (ADR 0012): it is restored. Apart from the app's
  "Remove the old folder" after a re-key (ADR 0020), `Remote::delete` is only
  called for sync-tool conflict files, after their content is stored. Never add another caller.
- **Only this format's folder of a place** (`Versioned::scoped`: `Scope::V2` is `v2/`,
  `Scope::V3(id)` is `v3/vault.json` and `v3/<id>/`) is listed, read or written; the
  app wraps every remote it syncs or checks in it. `FolderRemote` and `DropboxRemote` list `v2/` and `v3/`: elsewhere they only look for other
  formats' headers (`vault.json` at the root; `vN/vault.json`, `N` from 1 without leading
  zeros, `v`/`V`, not 2), never read them and never follow a link. So they cannot stop us.
  Only a genuine not-found means no header: a lookup refused (`restricted_content`, no
  permission) lists it as unreadable, so a newer format is never missed.
- A remote without `vault.json` is `Vanished` before any change, unless `may_start_empty`:
  then our header goes up first, before any object.
  Downloaded bytes are used only after `check`; header bytes are fetched again at the end.
- **No proof, no silent replacement.** Only `Relation` (never a clock, the base or a rev)
  lets a version replace another without `keep`; this includes uploads. `keep` makes sure
  an exact copy exists now. It is downloaded and compared (`there`) before the last remote
  version goes; afterwards `keep` and `still` run again, as the writer may have acted.
- A stamp has one parent: the version a writer changed. Never claim a version that lost.
- `FolderRemote` never creates its root. Every name of a path it touches passes
  `fsx::plain_name` (stricter on Windows). Tests that make files unreadable by mode are `cfg(unix)`.
- **Never overwrite blindly.** Every `put` carries an `Expect`; every `delete` a revision.
- Only layout paths sync (`vault.json`, `pages|snapshots|devices|relations|marks/<id>.wa`); the
  rest is ignored. Builds 0.3.0 and older know neither `relations/` nor `marks/` and so ignore
  them (ADR 0018, 0019).
- Two headers that both changed are merged by the sink; neither passphrase is dropped.
- A sink that answers `Conflict` leaves that path for a later round.
- A file one side cannot read or write (`RemoteEntry::unreadable`, `Io` naming it,
  `Unreadable`), or damaged on the remote (`Plan::Damaged`), is left alone, never taken as
  missing, and named once in `SyncReport::failed`; the others go on. Conflict files of a
  failed original wait and are never deleted; an error about the original, or about a copy
  being checked, fails only that path. Only an unreadable `vault.json` stops the round.
  `Versioned` names errors by vault path again, so a refused `v2/` file fails only itself;
  `Unreadable` carries the remote's `reason` for the log, never file contents.
- What cannot be guaranteed is listed in the architecture doc: keep that list honest.
- `SyncState` is saved with `write_atomic` after every completed step.
- Errors carry paths and short reasons only, never bodies or tokens. Tokens are wiped on drop
  and print as `<redacted>`; `HttpResponse` debug shows sizes, not bodies.
- Tests never touch the network or a real Dropbox: `dropbox/fake.rs` answers in-process.

## Tests

- `testkit::contract` runs the same checks on every remote (folder, memory, Dropbox fake).
- `engine/model.rs` (with `model_world.rs`, `model_texts.rs`, `model_harm.rs`, `model_remote.rs`):
  three devices and one remote with real lineage, edited and purged copies, joins that set
  versions aside, through losses on either side, stale edits, backups, clones, edits with
  bad stamps, locked rounds, cuts, faults and wrong locations. No text of any
  place may be lost or leave the remote, unless a writer replaced it there and the replacement
  still exists. `race_tests.rs`, `order_tests.rs`: changes during remote calls, order of steps. Never add an excuse. More cases:
  `WA_MODEL_CASES=150000 cargo test -p wa-sync --release --locked --lib engine::model` (~1 h).
- Other crates use `MemoryRemote` (`fail_next(Fault::…)`) to test their sync loop.

## Gate

```sh
cargo clippy -p wa-sync --all-targets --locked --no-deps -- -D warnings
cargo test -p wa-sync --locked
```
