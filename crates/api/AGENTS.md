# wa-api — the UI ↔ backend contract

Every feature the UI uses is a **call**: a struct implementing [`Call`] with a stable
`NAME` and a typed `Reply`. Nothing else crosses the bridge.

```mermaid
sequenceDiagram
    participant UI as wa-ui (WASM)
    participant App as wa-app (Tauri)
    participant WS as wa-workspace
    UI->>App: invoke("call", Request{name, args})
    alt session / sync / settings / export.to_folder
        App->>App: handle itself
    else everything else
        App->>WS: Workspace::handle(request, now)
    end
    App-->>UI: Ok(JSON reply) or Err(ApiError)
```

## Call families

| File | Calls | Handled by |
|---|---|---|
| `session.rs` | `session.status`, `vault.create/unlock/recover/lock` | app |
| `pages.rs` | `binder.tree`, `wiki.list`, `page.get/create/save_body/save_meta`; `SaveBodySince` (same name, adds `base`) replaces `SaveBody` | workspace |
| `organize.rs` | `page.move/trash/restore/purge`, `pages.titles` | workspace |
| `find.rs` | `search.titles`, `search.text`, `loose_ends.list` | workspace |
| `inbox.rs` | `inbox.capture/list/file` | workspace |
| `history.rs` | `snapshot.take/list/restore`, `draft.freeze` | workspace |
| `progress.rs` | `stats.week`, `bridge.get/set/last_open` | workspace |
| `sync.rs` | `sync.now/connect_folder/dropbox_begin/dropbox_finish/disconnect` | app |
| `settings.rs` | `settings.get/set` | app |
| `export.rs` | `export.markdown`, `export.compile` (workspace), `export.to_folder` (app) | both |

## Invariants

- A `NAME` is never reused for a different shape. Breaking change = new name.
- Replies and errors never carry passphrases; `ApiError` messages never carry writing.
- Types are plain data (serde). No logic here beyond `Request::new`, `decode_args`, `encode_reply`.

## Add a call (recipe)

1. Add the struct + `impl Call` in the right file (≤ 250 lines; split if needed) and re-export it in `lib.rs`.
2. Handle it: `crates/workspace/src/dispatch.rs` (content) or `crates/app` (vault, sync, settings).
3. Use it from the UI through the typed backend client in `crates/ui`.
4. Test the handler with JSON in/out; run `cargo xtask quick`.
