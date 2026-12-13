# wa-app — Tauri shell: session, lock, sync loop

The UI calls one command, `call(Request)`. This crate answers vault, sync, settings and
folder export and import calls and hands every other call to `Workspace::handle`. All logic lives in
`SessionManager`, which never touches Tauri: tests drive it on temporary folders.

| File | What lives there |
|---|---|
| `shell/web.rs` | Opens the windows (only the app's origin, no new windows); Dropbox pages and `link.open` (http, https with no user name, mailto) in the system browser |
| `shell.rs` | Tauri glue: plugins (log; opener and dialog from Rust only), `call` on `spawn_blocking`, folder pickers, events, exit and mobile background hooks |
| `session.rs`, `session/` | `SessionManager` (one `impl`), dispatch; `inner.rs` `Inner`, `Session`; `reply.rs` typed replies, secret calls wiped; `vault.rs` create/unlock/recover/lock; `forget.rs` forget this device's copy; `state.rs` status, settings, idle, workspace calls, export, import; `unlocked.rs` the open workspace (`opened`); `obey.rs` another device's request to lock (ADR 0020) |
| `sync.rs`, `sync/` | `RemoteConfig`, status; `calls.rs` connect (`adopt_during`), disconnect; `dropbox.rs` sign-in; `join.rs` header checks, joining rules; `round.rs`; `outcome.rs` pending count, header refresh; `guard.rs` lock hand-off; `sink.rs` answers the engine; `keep.rs` conflict copies (`keep/relation.rs`: a relationship that lost is kept as one flagged `conflict`; `keep_mark.rs`: another mark); `import.rs` `local/conflicts/` to pages, then markers for snapshots, relationships and marks of purged pages (ADR 0016, 0018, 0019); `peek.rs` decrypting; `token.rs` sealed Dropbox token |
| `store.rs`, `load.rs` | `VaultStore` (encrypting `Store`: stamps lineage, counts pending writes); reading objects, skipping unreadable ones |
| `settings.rs` | `settings.json` with this build's defaults (Android debug: privacy shield off, as `PrivacyShield.kt`); auto-lock clamped to 1–60 min on read; `quick_lock` (30 s, background at once) in `session/state.rs` |
| `shared.rs`, `shared/` | Text shared from other apps ([ADR 0024](../../docs/adr/0024-shared-text-in-memory.md)): filed as captures when unlocked, else held in `Inner.shared` (`Zeroizing`, ≤ 50, ≤ 100 000 chars) and filed by `open`; dropped by forget |
| `biometric.rs`, `biometric/` | Fingerprint unlock without Tauri ([ADR 0023](../../docs/adr/0023-fingerprint-unlock.md)): `local/biometric.json` (stamp, sealed key, wrapped secret; 0600), `enable`/`unlock` with the key store as closures, `Refusal`; `hex.rs`; tests with a fake key store |
| `shell/biometric.rs`, `shell/keystore.rs`, `shell/share.rs`, `shell/folders.rs` | `biometric.*` calls; the `keystore` and `share` plugins (Android; desktop: none), called from Rust only; folder pickers |
| `hardening.rs` | ADR 0011: `RLIMIT_CORE` 0 and not dumpable at startup (Linux, Android; Android debug stays dumpable) |
| `typed_path.rs` | Typed folder paths: `~`, `~/`, `~\` (Windows), full paths; `is_within` ignores case on Windows and macOS |
| `fence.rs`, `paths.rs`, `files.rs`, `export.rs`, `import.rs`, `timers.rs`, `clock.rs`, `error.rs` | Dev-vault fence; folders; local JSON and device id; plain-text export; reading a backup folder (`.md`, manifest and marks file, no hidden entries or links, 16 MiB a file, 512 MiB in all); auto-lock and sync threads; time; `AppError` |

Folders under `app_data_dir()` (Windows: `app_local_data_dir()`, `%LOCALAPPDATA%`, never the
roaming profile; `dev/` inside it in debug builds), all in the format folder
`v2/` so builds of other formats never see them: `v2/vault/` is the synced,
encrypted working copy; `v2/local/` holds `device.json`, `settings.json`, `remote.json`,
`sync-state.json`, `joining` (join mark), `secrets/dropbox.bin` (sealed), `biometric.json`
(Android fingerprint slot), and `conflicts/` (ciphertext).

## Calls and events

| Calls | Notes |
|---|---|
| `session.status`, `vault.create/unlock/recover/lock` | create seeds the demo world (debug) or the starter pages |
| `vault.forget_check`, `vault.forget` | unsynced = files `sync-state.json` lacks + `local/conflicts/` (no remote: all); forget needs "forget", consent when unsynced, then renames `v2/` to `v2.forgetting-*` in one step and deletes that (start sweeps leftovers; new device id), never the place |
| `sync.now/connect_folder/dropbox_begin/dropbox_pending/dropbox_finish/disconnect/unreadable_versions` (`sync.dropbox_console`: shell) | sync works in any state: a new device joins by connecting to a remote that holds a vault, then unlocks |
| `biometric.status/enable/disable/unlock` (shell) | `enable`: open vault + passphrase (Argon2id) + fingerprint; `unlock` refuses a stale stamp before any prompt; a stale slot or an invalidated key is deleted (`Retired`); `vault.recover` and `vault.forget` drop the slot and the key |
| `settings.get/set`, `export.to_folder` | export (`export.backup` of the call's scope): new, empty or earlier-export folder of the same scope (marker `.writer-aid-export` lists the files; stale ones are removed), never in the app data or sync folder; 0600/0700 |
| `folder.pick` (shell) | native folder picker, before the session manager, so it works while locked; the UI has no dialog permission |
| `import.from_folder` | reads a backup folder outside the app data into memory, then `import.files`; files it cannot read join the report's skipped list |
| every folder path | full path (Windows: `C:\…` or `\\server\share\…`), or `~` / `~/…` (`~\…` on Windows) from the home folder; other relative paths are refused |
| anything else | the workspace; `Locked` / `NoVault` errors otherwise |

Empty folder path on desktop: native picker (cancel = `Invalid`). Android: folder calls are
`Unsupported`. Events: `session` (`SessionStatus`), `sync` (`SyncStatus`). Every call counts
as activity except `page.refresh` (after a sync round), so the UI must not poll. `auto_lock_minutes` is 1–60.

```mermaid
stateDiagram-v2
    [*] --> NoVault
    [*] --> Locked: vault.json exists
    NoVault --> Unlocked: vault.create
    NoVault --> Locked: a sync round brings a vault
    Locked --> Unlocked: vault.unlock / vault.recover / biometric.unlock
    Unlocked --> Locked: vault.lock, idle, 60 s in background (quick lock: 30 s, at once), exit
    Locked --> NoVault: vault.forget
    Unlocked --> NoVault: vault.forget
```

```mermaid
sequenceDiagram
    participant T as timer or sync.now
    participant R as round (worker thread)
    participant E as wa_sync::sync_once
    participant K as Sink
    participant W as workspace
    T->>R: due (60 s, or 5 s after writes) / manual
    R->>R: session lock: take remote, phase Syncing
    R->>E: sync_once, lock dropped only around remote calls
    E->>K: check, inspect, keep(the version that loses)
    K->>W: installed: fold in before the lock goes
    R->>W: import local/conflicts
    R-->>T: phase and pending, events sync and session
```

## Invariants

- Fence: debug opens, creates and syncs only `Synthetic` vaults (`fast_insecure`), release
  only `Real` ones (`calibrate(800 ms)`). Checked on the header before any key derivation, on
  the opened vault, and on the remote's `vault.json` before every round.
- Lock drops `Unlocked`, its keys and a sealed Dropbox token; a remote opened before a lock is dropped after its round.
  Only a sign-in stays (10 min, RAM; `check_idle` expires it). `dropbox_finish` answers `Locked`
  without using the code, and never restores a sign-in cleared during the exchange.
- `vault.recover` holds the session lock while it replaces `vault.json`, as rounds do.
- **Lock requests** ([ADR 0020](../../docs/adr/0020-passphrase-change-and-rekey.md)): before each round
  `before_round` refreshes this device's file and answers `stayed_open` a request older than this
  session (`Floor`: already in its files at unlock, never by clocks). A later one sets
  `lock_asked_by`; `vault.lock` syncs, and the round that leaves nothing pending writes the answer
  (`owed`, kept across locks), then it locks, also offline. Without the UI, the timer's
  `check_idle` obeys after `GRACE_MS` (30 s); `foregrounded` never syncs on the main thread.
- **A re-key elsewhere** (ADR 0020, `sync/rekeyed.rs`, `session/follow.rs`): `paths.active()` is
  format 3 once `v3/local/active` exists (written last); `device`, `settings`, `remote` stay in
  `v2/local`. A `v3/vault.json` claiming this vault (stub or not) is staged in `v3/vault/`; v2
  rounds stop (`rekeyed::blocked`), never the unlock: the old passphrase opens `v2/`. The new one
  follows once `open_previous` proves the chain: token re-sealed, then `active`; `v2/` is never
  changed. After a full round every old version is imported (`stale.json`). Empty devices join `v3/`.
- **Change and re-key from here** (`rekey/`, ADR 0020): `rekey.change_passphrase` (format 3
  only) retires every other slot, then syncs. `rekey.start` (format 2 only) holds `rounds`, sends
  what waits, stages in `v3/local/rekey/`, journals (`rekey.json`, no key), sends with
  `Expect::Absent`, switches, writes the stub, then renames the stage and writes `active` last;
  `rekey.resume` needs the new passphrase. Both turn fingerprint unlock off. After each format 3
  round `after_round` rewrites a lost stub and counts late v2 writes; `rekey.remove_old` is
  refused until every listed device followed.
- `vault.create` takes `creating`, then `rounds`, so it never overlaps a join; it is refused
  with a remote set or objects without `vault.json`. Joining rules: [sync](../../docs/architecture/sync.md).
- `VaultStore` stamps each write with the version in memory as its parent, except stale saves
  (`put_unrelated`) (ADR 0013). Whatever
  replaces that version must call `VaultStore::holds`. Chains live in RAM; never save them.
- A record that cannot be written back whole is `Read::Newer` (`load.rs`). `VaultStore` never
  writes over a file it does not hold; `unreadable_files` counts them (ADR 0014).
- The UI gets problems it explains itself as `SyncStatus.problem`, never as wording.
- Rounds and connects see the place through `wa_sync::Versioned` (only `v2/`); another
  format's vault there sets `SyncStatus.other_versions`, and a join with only that is refused.
  Files a round could not read or write go to `SyncStatus.failed_files` (vault paths only).
- Vault files are never deleted (ADR 0012), except by `vault.forget`, on this device only.
  A remote without `vault.json` stops the round, unless `RemoteConfig::fresh`. Header bytes are checked in `Sink::check`, not before.
- Dropbox without a token reports an error phase at once, so the UI offers to link again. Passphrase and recovery calls wipe the request JSON.
- When sync brings a new `vault.json`, the open vault re-reads it (`reread_header`) or locks.
- The session mutex is never held across network I/O. The round lock serializes rounds and
  remote changes; the sync base survives only if `location` (Dropbox app key + account) matches.
- The backend knows no shared Dropbox key: the UI sends the key in `dropbox_begin`. A Dropbox
  remote always opens with the App key saved in `remote.json` (`open_remote`; `tests/own_key.rs`).
- A remote holding another vault is refused. A version is stored before `keep` answers `Ok`,
  in a copy that is checked on disk to hold exactly it (`keep.rs`, `is_copy_of`);
  files in `local/conflicts/` are removed only after their import.
- Logs and errors carry counts and categories only: no text, titles, paths, tokens.

## Tests and pitfalls

`cargo test -p wa-app --locked` (about 130 tests, ~40 s; `tests/editor*.rs` and `screen.rs` drive the real save queue, more seeds with `WA_EDITOR_CASES`; `rescue.rs` saves to purged pages; `prefix.rs` the format folder; `golden/` the fixtures; `calendar.rs` the calendar on two devices; joins use `tests/remote.rs`, never the network; `tests/canary.rs` greps every file for secrets). Desktop build:
`cd crates/app && cargo tauri build --debug --no-bundle -- --locked`.

- `shell::context` carries the crate's one `#[expect]`: `generate_context!` expands to
  `process::exit`, a `HashMap` and a large closure.
- `cfg(mobile)` code (background hook, folder refusal) only compiles in the Android build.
- Windows and macOS (`.github/workflows/cross-platform.yml`): tests that refuse writes by
  file mode are `cfg(unix)` (`header_writes.rs`, `editor::disk` is a no-op elsewhere);
  compare paths with `tests::slashed`, never `to_str()` (backslashes); disks ignore case,
  so never make two names that differ only by case. Exports keep `\n` line endings everywhere.
