# wa-api — the UI ↔ backend contract

Every feature the UI uses is a **call**: a struct implementing [`Call`] with a stable
`NAME` and a typed `Reply`. Nothing else crosses the bridge.

```mermaid
sequenceDiagram
    participant UI as wa-ui (WASM)
    participant App as wa-app (Tauri)
    participant WS as wa-workspace
    UI->>App: invoke("call", Request{name, args})
    alt session / sync / settings / export.to_folder / import.from_folder
        App->>App: handle itself
    else everything else
        App->>WS: Workspace::handle(request, now)
    end
    App-->>UI: Ok(JSON reply) or Err(ApiError)
```

## Call families

| File | Calls | Handled by |
|---|---|---|
| `session.rs` | `session.status`, `vault.create/unlock/recover/lock`, `vault.forget_check/forget` (this device only; typed `FORGET_WORD`) | app |
| `pages.rs` | `binder.tree`, `wiki.list`, `page.get/refresh/create/save_text/save_details`; saves carry `base`, the exact value the writer saw; `page.refresh` is not activity | workspace |
| `organize.rs` | `page.move/trash/restore/purge`, `pages.titles`, `page.peek` (a link card: title, kind, trashed, synopsis or first lines; `NotFound` when gone) | workspace |
| `find.rs` | `search.titles`, `search.text`, `loose_ends.list` | workspace |
| `mentions.rs` | `page.appearances` (manuscript pages naming a page, binder order, at most `SPOTS` spots each, counts complete), `mentions.link` (plain mentions → links through `page.save_text`; `at: None` = all; `NotFound` when that spot moved), `names.harvest` (at most `LIMIT`) | workspace |
| `inbox.rs` | `inbox.capture/list/file` | workspace |
| `history.rs` | `snapshot.take/list/restore`, `draft.freeze` | workspace |
| `marks.rs` | `read.pages`, `mark.add/edit/done/delete/page/list`: byte ranges of the body; marks never change it | workspace |
| `relations.rs` | `relation.list` (one page, both ways), `relation.all` (grouped by page, characters first), `relation.save` (a change carries `base`; changed since → `Invalid`), `relation.remove` | workspace |
| `progress.rs` | `stats.week`, `stats.words` (words outside the trash, read-only), `bridge.get/set/last_open` | workspace |
| `devices.rs` | `devices.list` (this device first; `build`, `seen`, how each answered this device's last request), `devices.lock_others` (cooperative; ADR 0020) | workspace |
| `sync.rs` | `sync.now/connect_folder/dropbox_begin/dropbox_pending/dropbox_finish/dropbox_console/disconnect/unreadable_versions` | app |
| `settings.rs` | `settings.get/set` (`quick_lock`: 30 s idle, lock in the background) | app |
| `share.rs` | `share.take` → `SharedReport` (counts only: filed, held, open the capture screen); Android share sheet, [ADR 0024](../../docs/adr/0024-shared-text-in-memory.md) | app (shell) |
| `biometric.rs` | `biometric.status/enable/disable/unlock` (Android fingerprint, [ADR 0023](../../docs/adr/0023-fingerprint-unlock.md)); `enable` carries the passphrase; prompts answer a `BiometricOutcome`, never an error for cancel or lockout | app (shell) |
| `export.rs` | `export.markdown`, `export.backup`, `export.compile` (workspace), `export.to_folder` (app; optional `scope`) | both |
| `folder.rs` | `folder.pick` (shell: native picker on desktop, reply `None` when cancelled; `Unsupported` on Android), `link.open` (http, https, mailto only) | app |
| `story.rs` | `calendar.get/set/use` (`set` carries `base`, the calendar it was edited from), `timeline.list`, `timeline.lens` ([ADR 0017](../../docs/adr/0017-story-dates-and-calendar.md)) | workspace |
| `dictionary.rs` | `dictionary.get/add/clear`: added spelling words, on a hidden page of kind `dictionary`; copies merge as a union, a Clear never undone ([ADR 0022](../../docs/adr/0022-offline-spelling.md)) | workspace |
| `continuity.rs` | `continuity.list`: findings (dangling links, undated scenes, named after death or before birth, out of order, odd relationships), each `info` or `check`, never an error; `key` is ids only | workspace |
| `import.rs` | `import.files` (workspace), `import.from_folder` (app); reply `ImportReport` with skipped files by name | both |

`saving.rs` is the save queue, shared by the UI and the app's tests. **A base moves only when
that exact value is shown, or a save of that exact value succeeds**; text and base wait together.
A reply with `Saved.moved_to` (the page was purged elsewhere) moves what waits to that page
(`finished_with`); `SessionStatus.lock_asked_by` names a device that asked this one to lock (save, then `vault.lock`); `SyncStatus.other_versions` says the place holds another format's vault;
`failed_files` names (by vault path) files the last round could not read or write. `app_key` is the
Dropbox App key the connection uses (public); `is_app_key` is the one check of a key's shape.

## Invariants

- A `NAME` is never reused for a different shape. Breaking change = new name.
- Replies and errors never carry passphrases; `ApiError` messages never carry writing.
- What the UI must react to is a typed value (`SyncStatus.problem`), never the wording of a message.
- Types are plain data (serde). No logic here beyond `saving` and `Request::new`, `decode_args`, `encode_reply`.

## Add a call (recipe)

1. Add the struct + `impl Call` in the right file (≤ 250 lines; split if needed) and re-export it in `lib.rs`.
2. Handle it: `crates/workspace/src/dispatch.rs` (content) or `crates/app` (vault, sync, settings).
3. Use it from the UI through the typed backend client in `crates/ui`.
4. Test the handler with JSON in/out; run `cargo xtask quick`.
