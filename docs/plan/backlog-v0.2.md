# Backlog v0.2 — next

| ID | Item | Value | Effort |
|---|---|---|---|
| WB-01 | ✓ Biometric unlock (Android Keystore key behind BiometricPrompt; [ADR 0023](../adr/0023-fingerprint-unlock.md)) | Unlock in one touch; then shorter auto-lock |  |
| WB-02 | Sealed inbox: captures encrypted to the vault's public key | Capture while locked; a thief gets write-only access | L |
| WB-03 | ✓ Share-to-app (Android share sheet) + launcher shortcut; [ADR 0024](../adr/0024-shared-text-in-memory.md) | Collect quotes and links from any app into the inbox |  |
| WB-04 | Darlings jar: cuts > 40 words kept in device-owned monthly logs, 90-day prune | Cut boldly | M |
| WB-05 | Paragraph three-way merge for conflicts | Fewer conflict copies | L |
| WB-06 | Corkboard of synopsis cards; split/merge scenes at cursor | Structural revision | L |
| WB-07 | Peek sheet on `[[links]]`; list views by kind; filter chips | Facts without leaving the scene | M |
| WB-08 | Ask the keyboard not to learn (IME no-personalized-learning, via wry) | Gboard never learns the manuscript | M |
| WB-09 | WebDAV remote (Koofr, Nextcloud) and S3 (Backblaze B2) | Free alternatives to Dropbox | XL |
| WB-10 | Import old Markdown/Obsidian drafts; EPUB reader copy | Bring past work in; reread on an e-reader | L |
| WB-11 | Secure copy (no clipboard history), keyboard check, lock on suspend | Fewer leak paths | M |
| WB-12 | Syncthing folder on Android (all-files access, opt-in) | Cloud-free sync | L |
| WB-13 | ✓ French typography: « », non-breaking spaces before ; : ! ? | Writing in French some days |  |
| WB-14 | ✓ Purging a page also deletes its snapshots (needs a `Store` delete for snapshots) | No leftovers after a purge |  |
| WB-20 | ✓ Settings › Security › Change passphrase, with a re-key and new words; device list and **Lock other devices**; every device follows a re-key ([ADR 0020](../adr/0020-passphrase-change-and-rekey.md)). Real passphrase change: the old passphrase stops working on every device after sync. Today, after a 24-word recovery, the old one may still open the vault | Shut out someone who knows the old passphrase |  |
| WB-21 | Dropbox fake server fidelity: case-insensitive paths, empty folder answering 200, cursor reset, paging duplicates, `Retry-After` | Tests catch what the real server does | M |
| WB-22 | ✓ `get_metadata` errors such as `restricted_content` can hide another format's header; treat them as unreadable, not absent | Never miss a newer format |  |
| WB-23 | Fixture gate run time grows linearly with history: use one `git log --raw -z -m` or cache by tree id | Fast CI as history grows | S |
| WB-24 | ✓ Plain-text backup: export (vault, part, pages) with full metadata and snapshots, import as new pages, export format 1 with golden fixtures ([ADR 0015](../adr/0015-plaintext-backup-format.md)). Android: needs folder access (SAF) | An escape hatch if the vault cannot be opened |  |
| WB-25 | ✓ Shared Writer Aid Dropbox app (WX-10, WX-12 Dropbox part): build-time `WA_DROPBOX_APP_KEY`, "Use my own Dropbox app" kept; [guide](../guides/dropbox-setup.md) | Friends sync without creating a Dropbox app |  |
| WB-26 | ✓ Writing sprints: 10/15/25/45 minutes from the page menu, time left and net words beside the word count, pause and stop, "Sprint over" with Again; memory only, a lock ends it (`stats.words`) | Focused bursts with a visible word delta |  |
| WB-30 | ✓ Mentions & appearances: a wiki page's details list the scenes naming it (links, title, aliases; possessives, French elisions), with Link and Link all; name harvester at `/wiki/names` with Create page and Ignore (memory only) | Spot unlinked names; stub pages in one tap |  |
| WB-28 | ✓ Relationships as records: two pages, a label each way, note, reserved story days; Details section both ways, Wiki → Relationships list; own folder, lineage and conflict copies, markers when a page is purged ([ADR 0018](../adr/0018-relationship-records.md)) | Who is what to whom, at a glance |  |
| WB-27 | ✓ Story dates on a custom calendar (months, weekdays, year label; dawn…night or HH:MM), a timeline with gaps and undated scenes, and a scene lens (neighbours in story time, ages of linked characters) ([ADR 0017](../adr/0017-story-dates-and-calendar.md)) | Keep an invented world's chronology straight |  |
| WB-29 | ✓ Read & mark: paginated reading view (scene, chapter, manuscript; swipes and arrows), marks kept apart from the prose (Fix, Cut, Check fact, Idea, Good, a note; re-attach after edits, detached when the text is gone), revision queue by kind and chapter ([ADR 0019](../adr/0019-reading-marks.md)). Editor decorations: WB-34 | Revise from a reader's seat without touching the text |  |
| WB-31 | ✓ Edit lens (page menu, Ctrl+Shift+E): repeated words, filter words, sentence-length bars and a summary line; English and French lists, guessed per page or set per device | See weak spots while revising, offline |  |
| WB-32 | ✓ Continuity lint (`/continuity`, from the Desk menu and the Timeline (binder bar)): dangling links, undated scenes, characters named after death or before birth, scenes out of order (tag `flashback` to allow), relationships with themselves or the trash; info or check, never error; filter by family, Hide per finding for the session; in memory only | Catch slips without rereading the book |  |
| WB-33 | ✓ Layout comfort: the Details panel folds to a strip (button, Ctrl+Shift+D); drag handles on the list and Details edges (min/max widths, double-click resets, arrow keys); widths and folding kept per device in local settings | More room for the text on desktop |  |
| WB-34 | ✓ Marks follow-ups: open marks highlighted in the editor (decorations by kind, following edits, toggle in the page menu kept per device); marks in the plain-text backup (`writer-aid-marks.json`, additive to format 1) and read back on import; Fix deep blue vs Cut red, with a line style per kind | Revise in the editor with the reader's notes in view |  |
| WB-35 | ✓ Rendered Markdown (Settings → Writing, per device, on by default): `*`, `_`, `**`, `~~`, `#`, `>` and link brackets hidden except on the lines being edited; italic, bold, heading sizes and quotes shown; `[[links]]` stay pills; the text never changes ([ADR 0021](../adr/0021-rendered-markdown.md)) | Read the draft as prose while writing it |  |
| WB-36 | ✓ Offline spelling, English and French: bundled Hunspell dictionaries and a small checker (WebView spellcheck checked and found wanting); wavy underlines, suggestions and Add to dictionary in the editor's menu, added words encrypted in the vault (hidden page of kind `dictionary`, copies merged as a union); skips links, code and addresses; Settings → Spelling: Off, English, French or Both ([ADR 0022](../adr/0022-offline-spelling.md)) | Catch typos without sending text anywhere |  |
| WB-37 | Second re-key: re-key a vault that is already format 3 (the passphrase change re-keys only from format 2) | Rotate the key again years later | M |
| WB-38 | After a 24-word recovery, **Keep only mine**: retire every other passphrase in one step | Shut out a lost passphrase right after a recovery | S |
| WB-39 | A lock request says why (passphrase change, or just locking) | Other devices know what is coming | S |
| WB-40 | Format 3 test vectors checked by a second, independent implementation | Catch a crypto slip one implementation cannot see | S |
| WB-41 | ✓ Small visual fixes: a Fix mark and a misspelling on one word both draw a wavy line; the "Iris" link pill wraps oddly at a line break (desktop); a blue focus box on the phone Details sheet's drag handle | Polish | S |
| WB-42 | ✓ Two hats: a Draft \| Edit switch in the page bar (phones: one button) and Ctrl+Shift+H; Draft hides the edit lens, spelling, reading marks and cards, Edit restores the writer's own toggles (a layer, never a change); Settings › Writing › Start in, per device | Write without distractions, revise with every aid |  |
| WB-43 | Edit the personal dictionary in the app: list, search and remove words (today only Clear exists) | Fix a word added by mistake | S |
| WB-44 | Screenshots of the app in the repository for newcomers, made by `cargo xtask shots` (scripted, never generated): a gallery page in `docs/`, refreshed when the UI changes | Learn the UI before installing | S–M |
