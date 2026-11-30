# wa-ui screens — writing and tools

Companion to [AGENTS.md](AGENTS.md). Each module's first doc line says what it does; this
page shows how the pieces fit.

## Writing screens

| Route / place | Module | What |
|---|---|---|
| `/page/:id` | `screens/page.rs` | Top bar (`bar`), sheet (`sheet/`), editor, details (`details/`), thumb bar (`thumbs`) |
| list pane, `/binder` | `screens/binder.rs` | `BinderPane` tree (`tree`, `row`, `menu/`, `actions`); `BinderScreen` outline on wide windows |
| list pane, `/wiki` | `screens/wiki.rs` | `WikiPane` by kind; `WikiScreen` card grid (`cards`) on wide windows |

- `page/session.rs` (`PageState`) holds the loaded page and its edited metadata; `open` flushes
  the previous page first. `saver.rs` sends one save at a time, newest text per page.
- `page/editor.rs` (`EditorRef`) binds `globalThis.WaEditor`; `mount.rs` mounts it once its
  node exists and sets `app.before_lock` to a flush.
- `?at=<byte offset>` places the cursor (`setCursor`) on open, and again when only `?at`
  changes on the same page.
- The thumb bar (`.wa-thumbbar.wa-page-thumbs`) shows on compact windows while the editor has
  focus; it sits on `--wa-keyboard-inset` + `--wa-inset-bottom` and hides the bottom bar.
- `page/changes.rs` counters tell the binder, wiki and snapshot lists to reload.
- Styles: `style/app-writing.css` (imports `app-writing-*.css`), linked by `index.html`.

## Tool screens

| Route | Module | What |
|---|---|---|
| `/` | `screens/desk.rs` | Greeting, bridge note, week, inbox and loose-end cards, recent pages, Stop for today |
| `/sync` | `screens/desk/sync.rs` | `SyncScreen`: status, Sync now, conflict copies (also a dialog from the desk, `/?sync`) |
| `/search` | `screens/search.rs` | Titles, Text and Loose ends tabs over one field (`?q=`, `?tab=`) |
| `/inbox` | `screens/inbox.rs` | Captures newest first; "File into…" (`inbox/file.rs`) |
| `/capture` | `screens/capture.rs` | One box; after saving goes back (or to the desk) |

- `QuickSwitcher` (`search/switcher.rs`) is mounted once in `AppShell`: Ctrl/Cmd+K opens it,
  on `/search` the keys focus the field instead.
- The sync chip links to `/sync`.
- `search/kit.rs`: page addresses (`page_href`, `page_at`), kind icons, query parameters,
  highlighted snippets.
- Styles: `style/app-tools.css` (imports `app-tools-*.css`), linked by `index.html`.

## Safe areas

Use `--wa-inset-top/bottom/left/right` (defined in `layout.css`), never `env()` directly:
on Android the InsetBridge pushes `--wa-safe-*` because the WebView misreports the gesture bar.
