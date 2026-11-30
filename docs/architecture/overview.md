# Architecture overview

Rust everywhere, plus one TypeScript island (the editor). Crates are small; arrows mean "depends on".

```mermaid
flowchart TD
    app["wa-app: Tauri shell, lock, sync loop"] --> workspace
    app --> vault
    app --> sync
    app --> api
    ui["wa-ui: Leptos UI (wasm)"] --> api
    ui -.->|"demo backend only"| workspace
    workspace["wa-workspace: service layer"] --> api
    workspace --> search
    sync["wa-sync: engine + remotes"] --> vault
    vault["wa-vault: crypto, files"] --> domain
    api["wa-api: typed calls"] --> domain
    search["wa-search: in-memory index"] --> domain
    workspace --> domain
    ui --> domain
    app --> domain
    ui --- editor["editor/: CodeMirror island (TS)"]
```

## One request, end to end

```mermaid
sequenceDiagram
    participant U as wa-ui
    participant A as wa-app (call command)
    participant W as wa-workspace
    participant V as wa-vault
    participant D as Disk
    participant S as wa-sync
    U->>A: Request (call name + JSON)
    A->>W: handle(Call)
    W->>V: write page
    V->>D: encrypt, pad, write one file
    W-->>A: typed reply
    A-->>U: Result or ApiError
    A->>S: sync loop notices change
    S->>D: read changed file
    S->>S: put to remote
```

Vault, sync and settings calls are answered in `wa-app`; page, find, history, inbox, progress and export calls in `wa-workspace`.

## Crates

| Crate | Role | Guide |
|---|---|---|
| `wa-domain` | Pure types: page, kind, link, rank, markers, stats | [AGENTS](../../crates/domain/AGENTS.md) |
| `wa-api` | `Call` structs, `Request`, `ApiError`; the UI/backend contract | [AGENTS](../../crates/api/AGENTS.md) |
| `wa-vault` | Keyslots, recovery phrase, encrypted file layout | [AGENTS](../../crates/vault/AGENTS.md) |
| `wa-sync` | Sync engine, `Remote` trait, folder and Dropbox remotes | [AGENTS](../../crates/sync/AGENTS.md) |
| `wa-search` | Fuzzy and full-text index, rebuilt at unlock | [AGENTS](../../crates/search/AGENTS.md) |
| `wa-workspace` | Handlers for page calls over vault and search | [AGENTS](../../crates/workspace/AGENTS.md) |
| `wa-app` | Tauri desktop and Android shell, lock, sync loop | [AGENTS](../../crates/app/AGENTS.md) |
| `wa-ui` | Leptos screens, design system, demo backend | [AGENTS](../../crates/ui/AGENTS.md) |
| `editor/` | CodeMirror 6 island | [AGENTS](../../editor/AGENTS.md) |
| `xtask` | Gates and dev automation | [AGENTS](../../xtask/AGENTS.md) |

## Rules that shape it

- The UI never touches disk or network; it only sends `wa-api` calls.
- `wa-domain` has no I/O. `wa-api` depends only on `wa-domain`.
- Decrypted text lives in RAM only; one writer per file ([data model](data-model.md)).
- Add a feature: [CONTRIBUTING](../../CONTRIBUTING.md); decisions: [ADRs](../adr/).
