# wa-app — Tauri shell: session, lock, sync loop

The UI calls one command, `call(Request)`. This crate answers vault, sync, settings and
folder-export calls and hands every other call to `Workspace::handle`. All logic lives in
`SessionManager`, which never touches Tauri: tests drive it on temporary folders.

| File | What lives there |
|---|---|
| `shell.rs` | Tauri glue: plugins (log; opener and dialog from Rust only), `call` on `spawn_blocking`, folder pickers, events, exit and mobile background hooks |
| `session.rs`, `session/` | `SessionManager` (one `impl`), `Inner`, `Session`, dispatch; `reply.rs` typed replies, secret calls wiped; `vault.rs` create/unlock/recover/lock; `state.rs` status, settings, idle, workspace calls, export; `unlocked.rs` the open workspace |
| `sync.rs`, `sync/` | `RemoteConfig`, status, remote check; `calls.rs` connect, Dropbox, disconnect; `round.rs`; `outcome.rs` pending count, reloads, header refresh; `guard.rs` lock hand-off; `sink.rs` conflict copies; `peek.rs` decrypting theirs; `token.rs` sealed Dropbox token |
| `store.rs`, `load.rs` | `VaultStore` (encrypting `Store`, counts pending writes); reading objects, skipping unreadable ones |
| `settings.rs` | `settings.json` with this build's defaults (Android debug: privacy shield off, as `PrivacyShield.kt`); auto-lock clamped to 1–60 min on read |
| `hardening.rs` | ADR 0011: `RLIMIT_CORE` 0 and not dumpable at startup (Linux, Android; Android debug stays dumpable) |
| `fence.rs`, `paths.rs`, `files.rs`, `export.rs`, `timers.rs`, `clock.rs`, `error.rs` | Dev-vault fence; folders; local JSON and device id; plain-text export; auto-lock and sync threads; time; `AppError` |

Folders under `app_data_dir()` (`dev/` inside it in debug builds): `vault/` is the synced,
encrypted working copy; `local/` holds `device.json`, `settings.json`, `remote.json`,
`sync-state.json`, `secrets/dropbox.bin` (sealed), and `conflicts/` (ciphertext).

## Calls and events

| Calls | Notes |
|---|---|
| `session.status`, `vault.create/unlock/recover/lock` | create seeds the demo world (debug) or the starter pages |
| `sync.now/connect_folder/dropbox_begin/dropbox_finish/disconnect` | sync works in any state: a new device joins by connecting, then unlocks |
| `settings.get/set`, `export.to_folder` | export: new, empty or earlier-export folder (marker `.writer-aid-export` lists the files; stale ones are removed), never in the app data or sync folder; 0600/0700 |
| anything else | the workspace; `Locked` / `NoVault` errors otherwise |

Empty folder path on desktop: native picker (cancel = `Invalid`). Android: folder calls are
`Unsupported`. Events: `session` (`SessionStatus`), `sync` (`SyncStatus`). Every call counts
as activity, so the UI must not poll. `auto_lock_minutes` is 1–60.

```mermaid
stateDiagram-v2
    [*] --> NoVault
    [*] --> Locked: vault.json exists
    NoVault --> Unlocked: vault.create
    NoVault --> Locked: a sync round brings a vault
    Locked --> Unlocked: vault.unlock / vault.recover
    Unlocked --> Locked: vault.lock, idle, 60 s in background, exit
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
    E->>W: downloaded object folded in before the lock goes
    E->>K: on_conflict(theirs): decrypt, add_conflict_copy
    R->>W: rebuild from disk if files were deleted
    R-->>T: phase and pending, events sync and session
```

## Invariants

- Fence: debug opens, creates and syncs only `Synthetic` vaults (`fast_insecure`), release
  only `Real` ones (`calibrate(800 ms)`). Checked on the header before any key derivation, on
  the opened vault, and on the remote's `vault.json` before every round.
- Lock drops `Unlocked`, its keys and a sealed Dropbox token; a remote opened before a lock is dropped after its round.
- `vault.create` runs under `creating`; passphrase and recovery calls wipe the request JSON.
- When sync brings a new `vault.json`, the open vault re-reads it (`reread_header`) or locks.
- The session mutex is never held across network I/O. The round lock serializes rounds and
  remote changes; a new remote always starts with an empty sync base (an old one deletes).
- A remote holding another vault id is refused. Conflict "theirs" is stored before `Ok`.
- Logs and errors carry counts and categories only: no text, titles, paths, tokens.

## Tests and pitfalls

`cargo test -p wa-app --locked` (37 tests, ~1 s; `tests/canary.rs` greps every file for secrets). Desktop build:
`cd crates/app && cargo tauri build --debug --no-bundle -- --locked`.

- `shell::context` carries the crate's one `#[expect]`: `generate_context!` expands to
  `process::exit`, a `HashMap` and a large closure.
- `cfg(mobile)` code (background hook, folder refusal) only compiles in the Android build.
