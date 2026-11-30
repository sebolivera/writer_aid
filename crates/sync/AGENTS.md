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
    engine -->|"theirs"| sink["ConflictSink (app: conflict copy)"]
    subgraph remotes
        folder["FolderRemote"]
        memory["MemoryRemote (tests)"]
        dropbox["DropboxRemote"] --> http["Http: UreqHttp or fake"]
    end
```

## Files

| File | What lives there |
|---|---|
| `engine.rs` | `sync_once`, `SyncReport`, `ConflictSink`, per-path dispatch |
| `engine/steps.rs`, `engine/merge.rs` | One-sided steps; both-changed cases and sync-tool conflict files |
| `layout.rs` | Which paths sync; mapping `*.sync-conflict-*` / `(conflicted copy)` names back |
| `local.rs`, `state.rs` | Working-copy access; the persisted three-way base |
| `remote.rs`, `error.rs` | `Remote`, `RemoteEntry`, `Expect`; `SyncError` (alias `RemoteError`) |
| `folder.rs`, `memory.rs` | Folder remote (SHA-256 revisions); in-memory remote with `Fault` injection |
| `http.rs` | `Http` trait, `HttpResponse`, `UreqHttp` (HTTPS only, timeouts, no gzip) |
| `dropbox.rs`, `dropbox/` | Dropbox remote, API shapes, PKCE sign-in, wiped and redacted tokens |
| `testkit.rs` | Test-only: recording sink, replica helper, the shared remote contract |

## Invariants

- **Never overwrite blindly.** Every `put` carries an `Expect`; every `delete` a revision.
- Only layout paths sync (`vault.json`, `pages|snapshots|devices/<id>.wa`); the rest is ignored.
- Both sides changed a file: theirs goes to the sink first, then ours is uploaded.
  `vault.json` never reaches the sink: the remote version wins and the report says so.
- `SyncState` is saved with `write_atomic` after every completed step.
- Errors carry paths and short reasons only, never bodies or tokens. Tokens are wiped on drop
  and print as `<redacted>`; `HttpResponse` debug shows sizes, not bodies.
- Tests never touch the network or a real Dropbox: `dropbox/fake.rs` answers in-process.

## Tests

- `testkit::contract` runs the same checks on every remote (folder, memory, Dropbox fake).
- `engine/model.rs`: two replicas, one `MemoryRemote`, random writes, deletes, syncs and faults;
  both replicas must equal the remote and no unreplaced write may be lost.
- Other crates use `MemoryRemote` (`fail_next(Fault::…)`) to test their sync loop.

## Gate

```sh
cargo clippy -p wa-sync --all-targets --locked --no-deps -- -D warnings
cargo test -p wa-sync --locked
```
