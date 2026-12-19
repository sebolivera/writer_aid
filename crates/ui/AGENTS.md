# wa-ui — the Leptos UI

Leptos 0.8 (CSR) compiled to wasm by Trunk. Talks only through `wa-api` calls: to the Tauri app
(`invoke("call", { request })`), or with feature `demo` to `wa-workspace` in the tab.

## Module map

| Path | What |
|---|---|
| `main.rs`, `app.rs` | Mount; providers, router, session guard (not unlocked → `/unlock`), snackbar |
| `backend.rs` + `tauri.rs` / `demo.rs` | `backend::call`, `pick_folder`; Tauri events, back button (only Rust opens web pages) |
| `state.rs` + `state/` | `AppState` (`use_app()`): session, settings, sync, titles, toasts, `sprint`…; `Linking` (`use_linking()`), `Attempt`, `BackHook`; `app_key` the shared Dropbox app |
| `shared.rs` | `SharedText` (inside the router): `share.take` at start, on return to the screen and after unlock; snackbar, Inbox refresh, `/capture` for the shortcut; `Held` count for the lock screen |
| `layout.rs` + `places.rs`, `nav.rs` | Adaptive shell: rail, list pane, `Outlet`, inspector, bottom bar, FAB |
| `layout/panes.rs`, `fold.rs` | Wide windows: drag handles (`Splitter`) on the list and Details edges, folding Details (`FoldButton`, strip, Ctrl+Shift+D); `Settings.layout` per device |
| `components/` | One component per file, re-exported by `components.rs`; all shown at `/gallery` |
| `screens/` | One module per route; writing and tool screens in [SCREENS.md](SCREENS.md) |
| `theme.rs`, `platform.rs`, `clock.rs`, `start.rs` | `data-theme`, keyboard, `focus` (focus and scrolling), window class, time, `?theme=` |
| `style/app-*.css` | Our CSS on top of the design system (`main.css` is the design agent's) |

## Shell contract (screens plug in here)

- Routes live in `app.rs`; every route except `/unlock` renders inside `AppShell`'s main pane.
- A screen renders `<TopBar title back=… >actions</TopBar>` then `<PaneBody>…</PaneBody>`.
- List pane: `screens::binder::BinderPane` or `screens::wiki::WikiPane`, chosen by the route and,
  on `/page/:id`, by the kind of `app.current_page` (the page screen sets it). Phones show the
  pane at `/binder` and `/wiki`; the main views there (`BinderScreen`, `WikiScreen`) are for
  wide windows. `use_shell()` gives `list`, `list_open`, `focus` (editor only), `place`.
- Inspector (≥ 1024 px): call `use_inspector(|| view! { … }.into_any())` in a screen; put
  `layout::fold::FoldButton` in its top bar. `Shell.sizes` holds the live pane widths and the
  folded state (`style/app-panes.css` caps them at 34vw); phones never see handles or strip.
- Phones reach Inbox, Settings and Lock from the Desk top bar; keep those actions.
- Editor: set `app.before_lock` to a save while a page is open (`lock_now` awaits it);
  `app.dark()` for its theme; CSS vars `--wa-editor-font` / `--wa-editor-size` on `<html>`.
  `vendor/wa-editor.js` is loaded by `index.html` before the wasm (`globalThis.WaEditor`).

## Writing and tool screens

Page, binder, wiki, relationships, desk, search, inbox, capture and `/sync`: see [SCREENS.md](SCREENS.md).
Styles are linked in `index.html` (no runtime injection); use `--wa-inset-*` for safe areas.

## Calling the backend

```rust
let app = use_app(); // in the component body, never in a handler
spawn_local(async move {
    match app.call(&wa_api::Binder).await { Ok(tree) => rows.set(tree), Err(e) => app.toasts.error(&e) }
});
```

`ApiError::Locked` from any call marks the session locked and the guard opens `/unlock`.
After creating, renaming or trashing pages call `app.refresh_titles()`; after captures
`app.refresh_inbox()`. Toasts: `show`, `error` (plain words, never details), `with_action` (Undo).

Autosave (`screens/page/saver.rs`) drives `wa_api::saving::SaveQueue`: one call at a time, each
with its exact base. **Everything put on screen comes from `saver::load`**, after a flush and
never from a reply older than the last save: unsaved changes stay, and the writer is told.
A save answered with `moved_to` (page purged elsewhere) opens that new page with a calm message.
After a sync, `PageState::refresh` sends `page.refresh` and updates the text around the cursor.
Failed saves wait unchanged, do not hold up other pages, and go out again after an unlock.
Dropbox: a build with `WA_DROPBOX_APP_KEY` (checked at compile time; empty = none) offers
"Connect Dropbox" with that shared app, and "Use my own Dropbox app" for a typed key;
without it only the key. Linking again follows `SyncStatus.app_key`, never another app.
Passphrase and recovery-word fields use `autocomplete="off"`; keys, codes and paths also
`FieldKind::Exact` (no correction; Gboard may still suggest).

## Demo, build, screenshots

- `cargo xtask demo` (port 8080) or `cargo xtask shots [--only NAME]` (list in `shots.toml`).
  Demo starts unlocked; `?locked`, `?novault`, `?join=form|empty|code|cut|gone|found|lost|paused`, `?others`, `?failed`, `?dropbox=builtin`, `?sprint=running|over`, `/settings?asked[=dialog]` (Devices: asked to lock, the phone answered), `?fingerprint[=on]` (fingerprint unlock offered, or on), `/settings?rekey=form|lock|copying|stopped|words|confirm|done|remove` (Change passphrase at a step; `done`: re-keyed, the old tablet behind), `?shared` (shared text held while locked), `?lens` (edit lens on a page), `?hat=draft|edit` (that hat on a page), `?tip=spell|mark|lens|link` (that editor card open), `?details` (a page's details sheet), `?folded` (Details folded), `?panes=wide` (wider list and Details), `/settings?forget[=unsynced]` or `/unlock?locked&forget[=unsynced]` (forget dialog), `?theme=light|dark`; any passphrase unlocks;
  sync is a fake Dropbox "synced 2 minutes ago"; `export.to_folder` and `import.from_folder` are
  Unsupported; `/settings?backup=export|import` opens the backup dialog (`settings/backup.rs`,
  also opened from the binder row menu; hidden on Android).
- Trunk copies `style/`, `assets/`, `vendor/wa-editor.js` and `vendor/third-party-licenses.txt`
  (pre-build hook `cargo xtask editor`), builds offline and `--locked`. Settings → About links to
  `/settings/licenses` (`settings/licenses.rs`), which fetches that file. Set `TRUNK_SKIP_VERSION_CHECK=true` to stop its update check.
- Tests: `cargo test -p wa-ui` (pure logic, demo session with `--features demo`, sprite check).
  Clippy: wasm with and without `demo`, and native.

## Pitfalls

- `clippy::future_not_send`: no `async fn` that awaits a JS future; use `async move` blocks in
  `spawn_local`, or return `backend::LocalFuture`.
- Wildcard imports are banned, `leptos::prelude::*` too: import each item. Fast path: write the
  glob, run `cargo clippy --fix`, then delete the imports rustc reports unused.
- Items are `pub` inside `pub mod`s: a binary otherwise flags `#[component]` builders as
  unreachable and unused API as dead. `main.rs` holds the one `#![expect]` the component macro needs.
- Icon names must exist in `assets/icons.svg` (a test scans literals); see `design/README.md`.
- `base.css` zeroes margins; `app-shell.css` re-centers modal dialogs. Dialogs, sheets and menus
  register with `app.overlays`, so Escape and the Android back button close them.
- Never log or toast the writer's text, titles or passphrases.
- A component's own `on:click` must not unmount it when callers add `on:click` too: a real
  click runs reactive work between listeners, so theirs never ran (menus close from `.wa-menu`).
