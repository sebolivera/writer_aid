# wa-ui screens — writing and tools

Companion to [AGENTS.md](AGENTS.md). Each module's first doc line says what it does; this
page shows how the pieces fit.

## Writing screens

| Route / place | Module | What |
|---|---|---|
| `/page/:id` | `screens/page.rs` | Top bar (`bar`), sheet (`sheet/`), editor, details (`details/`), thumb bar (`thumbs`) |
| list pane, `/binder` | `screens/binder.rs` | `BinderPane` tree (`tree`, `row`, `menu/`, `actions`); `BinderScreen` outline on wide windows |
| list pane, `/wiki` | `screens/wiki.rs` | `WikiPane` by kind; `WikiScreen` card grid (`cards`) on wide windows |
| `/read?from=<id>`, `/read` | `screens/read.rs` | Reading view: `text` (pieces tied to body bytes), `pager` (CSS columns, page per session), `select` (DOM selection → byte range), `dialog`; demo `&mark` opens the dialog |
| `/marks` | `screens/marks.rs` | Revision queue: filters by kind, chapter, open/done; a row opens `/page/:id?at=` |
| `/wiki/names` | `screens/wiki/names.rs` | Name harvester (`names.harvest`): rows (`row`) with examples, Create page (kind chips), Ignore |

- `page/session.rs` (`PageState`) holds the loaded page and its edited metadata; `open` flushes
  the previous page first. `saver.rs` sends one save at a time and decides what is shown.
- `page/editor.rs` (`EditorRef`) binds `globalThis.WaEditor`; `mount.rs` mounts it once its
  node exists and sets `app.before_lock` to a flush.
- Writing sprint (`state/sprint.rs`, pure clock in `sprint/timer.rs`): memory only, started
  from the page menu (`page/sprint.rs`); its pill sits in `Progress` beside the word count.
  Delta = `stats.words` now − at the start (polled every 5 s, after a flush at the end);
  a lock ends it quietly. Demo: `?sprint=running|over`.
- Edit lens: `Shell.lens` (memory only), toggled from the page menu or Ctrl/Cmd+Shift+E
  (`page.rs`), sent as `lens` in the editor config; its language is
  `EditorPrefs.lens_language` (Settings → Writing). Demo: `?lens`; `/page/demo:fr_essai` is
  a French note. The page menu's "Export as plain text…" (not on Android) opens the binder's
  backup dialog for the page and what is under it, wiki pages too.
- Two hats (`page/hat.rs`): `HatSwitch` in the page bar (segmented on wide windows, one chip
  on phones) or Ctrl/Cmd+Shift+H sets `Shell.hat` for the session; unset, the page wears
  `EditorPrefs.hat` (Settings → Writing → Start in). Sent as `draft`, a layer over the lens,
  spelling and marks settings. Turning the lens or marks on from the menu puts on Edit.
  Demo: `?hat=draft|edit`.
- Editor cards (spelling, reading mark, lens, link): drawn by the editor; a link card's
  `peek` event is answered with `page.peek` (`page/events.rs`). Demo: `?tip=spell|mark|lens|link`.
- Rendered Markdown: `EditorPrefs.markup` (Settings → Writing, `settings/writing.rs`), sent
  as `rendered`; on unless the writer turns it off.
- Spelling: `EditorPrefs.spelling` (Settings → Spelling, `settings/spelling.rs`), sent as
  `spelling`; added words come from the vault (`dictionary.*` calls, `state/dictionary.rs`,
  `use_dictionary()`), sent as `spellWords`; the editor's `add-word` event calls
  `dictionary.add`. Dictionaries: `assets/dict/` (licences beside them).
- Reading marks in the editor (`page/highlights.rs`): `mark.page` after each load or newer
  version, each sync round and each time they are turned on, once saves settle, sent only if
  the editor still holds the stored text; the page menu's "Reading marks" toggles
  `EditorPrefs.marks` (per device). Kind inks and line styles
  are shared with `/read` (`style/app-read.css`, `editor/src/readmarks.ts`).
- `?at=<byte offset>` places the cursor (`setCursor`) on open, and again when only `?at`
  changes on the same page.
- The thumb bar (`.wa-thumbbar.wa-page-thumbs`) shows while the editor has focus on compact
  windows, and on any window while the keyboard is up; it sits on `--wa-keyboard-inset` +
  `--wa-inset-bottom` and hides the bottom bar. With the keyboard up only the text and the bar
  show; a window under 400 px tall (a phone in landscape) also hides the page bar.
- Details › "Mentioned" (`details/mentions.rs`): on wiki pages the scenes first
  (`appearances.rs`, `page.appearances`, reloaded on `changes` and title or alias edits), with
  Link / Link all (`mentions.link`; refused while that scene has unsaved text) and an Undo that
  is a plain `page.save_text`; then the other linking pages. `?details` opens the sheet on phones.
- Ignored harvester names live in memory (`names::ignore`); `SessionGuard` forgets them on
  lock. Never in settings: names are writing and `settings.json` is plain text.
- `details/relations/`: the Relationships section (both ways: "Iris — sister of" on Maren's
  page), its dialog (`editor.rs`, the sheet's `Picker` finds the other page) and the pure
  form (`form.rs`: direction kept, ready-made pairs).
- Details: `details/when.rs` (+ `when/moment.rs`) picks a story date through the calendar
  (day, month, year selects, or a day number; time of day with suggestions);
  `details/lens.rs` shows the scenes before and after it and ages of linked characters.
- Wide windows show the details in the inspector (`InspectorPane`), whose top bar folds it to
  a strip (`layout/fold.rs`, Ctrl/Cmd+Shift+D); phones keep the bottom sheet.
- `page/changes.rs` counters tell the binder, wiki, snapshot and relationship lists to reload.
- Styles: `style/app-writing.css` (imports `app-writing-*.css`), linked by `index.html`.

## Tool screens

| Route | Module | What |
|---|---|---|
| `/` | `screens/desk.rs` | Greeting, bridge note, week, inbox and loose-end cards, recent pages, Stop for today |
| `/sync` | `screens/desk/sync.rs` | `SyncScreen`: status, Sync now, conflict copies, files sync could not reach (also a dialog from the desk, `/?sync`) |
| `/search` | `screens/search.rs` | Titles, Text and Loose ends tabs over one field (`?q=`, `?tab=`) |
| `/inbox` | `screens/inbox.rs` | Captures newest first; "File into…" (`inbox/file.rs`) |
| `/capture` | `screens/capture.rs` | One box; after saving goes back (or to the desk) |
| `/relationships` | `screens/relations.rs` | Every page with relationships, characters first (from the wiki pane and board, which stay current: `Place::Relationships`); read-only |
| `/timeline` | `screens/timeline.rs` | Dated pages in story order with gaps, then undated scenes; from the binder bar |
| `/continuity` | `screens/continuity.rs` | Findings of `continuity.list` as cards (`card`); filter chips and sentences in `text`; Hide keeps keys (ids only) in memory, forgotten on lock; from the Desk menu and the Timeline bar |
| `/timeline/calendar` | `screens/timeline/calendar.rs` | Story calendar form (`form`, `months`), other versions sync kept (`others`) |

- `QuickSwitcher` (`search/switcher.rs`) is mounted once in `AppShell`: Ctrl/Cmd+K opens it,
  on `/search` the keys focus the field instead.
- The sync chip links to `/sync`.
- `search/kit.rs`: page addresses (`page_href`, `page_at`), kind icons, query parameters,
  highlighted snippets.
- Styles: `style/app-tools.css` (imports `app-tools-*.css`), linked by `index.html`.

## Unlock and joining

`screens/unlock.rs` picks the part by step, session and whether a remote is set.

| Part | When |
|---|---|
| `welcome`, `create`, `words` | No vault, no remote |
| `join` | "Join my existing vault": Dropbox, plus a folder on desktop |
| `finish` | No vault but a remote: progress, or Try again / link again / recover / disconnect |
| `locked`, `recover` | A vault; "Vault found" if it just arrived. "Not this vault? Forget it on this device…" opens `settings/forget.rs` without unlocking |

- `flow.rs`: steps, `part()` (what shows) and `Flow`, the state that outlives each part, so a
  running create always delivers its words. Making a vault ignores session news.
- `back.rs`: `back()` is the one rule for the Back arrow (`title.rs`) and the system Back
  (`BackHook`). It stays on the 24 words, during calls and on an unfinished join; only
  Welcome and Locked leave the app. Welcome offers a sign-in that still waits for its code.
- `state/linking.rs`: the Dropbox sign-in, shared by every form. Each form calls `resume` once
  when it appears: `DropboxPending` decides between the code and the key. `ApiError::Locked`
  keeps the code for after the unlock; after another failure the backend is asked again.
- Shared with Settings, in `settings/sync/`: `DropboxLink`, `Console`, `Address` and `FindKey`
  (`guide.rs`), `AttemptError`, `DisconnectButton` (`Stopping::Join` in a join), `connect_folder`.
- `finish::way` picks the main action: Try again, or Link Dropbox when access is lost.
- `paused.rs`: sync stopped at an empty or disconnected location. Never offer deleting,
  creating, disconnecting or linking again there.
- Settings offers "Connect Dropbox again" from an error until a sync works, and while a
  sign-in waits; `/sync` shows the reason and links there.
- `platform/focus.rs`: a new step focuses its title or first field, a refused form its first
  invalid field. Errors, and the typed field with its button, scroll into view.
- `backend::preview()` is the demo's `?join=` state, always `None` in the app.

## Safe areas

Use `--wa-inset-top/bottom/left/right` (defined in `layout.css`), never `env()` directly:
on Android the InsetBridge pushes `--wa-safe-*` because the WebView misreports the gesture bar.
