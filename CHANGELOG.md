# Changelog

Notable changes, newest first. Format: [Keep a Changelog](https://keepachangelog.com/en/1.1.0/);
versions follow [SemVer](https://semver.org/). A new vault format is always a major change
for the data, and gets its own folder ([ADR 0014](docs/adr/0014-vault-format-2.md)).

## Unreleased

### Added

- **Ready for a re-key** (ADR 0020, part 2; no button yet): when another device re-keys the vault,
  this one stops syncing and says so; the old passphrase still opens it. The new one follows,
  and what it never sent comes back as conflict copies. 0.4.1 and older stop and change nothing.
- **Fingerprint unlock** on Android (Settings → Security, off by default; WB-01): turning it on
  asks for the passphrase, then a finger. The passphrase always works too. It turns itself off
  after a new passphrase, a recovery or a newly enrolled fingerprint; once on, **Lock sooner**
  locks after 30 seconds and as soon as you leave the app
  ([ADR 0023](docs/adr/0023-fingerprint-unlock.md)).
- **Share to Writer Aid** on Android (WB-03): text and links shared from any app become Inbox
  captures. While the vault is locked they wait in memory only until you unlock, and the lock
  screen says so. Long-press the app icon for **New capture**
  ([ADR 0024](docs/adr/0024-shared-text-in-memory.md)).
- **Settings › Devices** lists every device that wrote to the vault: its name, when it was last
  active and its app version. **Lock others…** asks each one to save its open text, send it, and
  lock at its next sync; the list shows which did, and which answered *still open* because
  the app was closed and opened again after hearing it. An offline device, or one on 0.4.1 or older, cannot
  hear it ([ADR 0020](docs/adr/0020-passphrase-change-and-rekey.md)).
  Update every device: 0.4.1 keeps the new keys but neither shows nor obeys them.
- **Roomier desktop layout** (WB-33): fold the Details panel to a thin strip (its arrow, or
  Ctrl+Shift+D) and drag the edges of the page list and Details to resize them; double-click
  an edge to reset, or use the arrow keys on it. Remembered on each device; phones unchanged.
- **Reading marks while you edit** (WB-34): open marks show on the text in the editor, each
  kind with its own line (Fix wavy, Cut struck through, Check fact double, Idea above, Good
  solid) and a light tint; they follow your edits and never change the text. Page menu ›
  Reading marks hides them on this device.
- The plain-text backup now holds the marks of its pages (`writer-aid-marks.json`, open and
  done), and importing it brings them back. Older versions import such a backup without marks.
- **Rendered Markdown** (Settings → Writing, per device, on by default; WB-35): `*`, `_`,
  `**`, `#`, `>` and link brackets disappear except on the line you are editing, leaving
  italic, bold, headings and quotes. The text stays exactly as you typed it.
- **Spelling, offline** (Settings → Spelling: Off, English, French or Both; WB-36): misspelled
  words get a wavy underline; right-click or long press for suggestions or **Add to
  dictionary** (kept encrypted in the vault, on a hidden page, shared by your devices;
  Settings can clear it). Bundled dictionaries, nothing sent anywhere; links, code and web
  addresses are skipped ([ADR 0022](docs/adr/0022-offline-spelling.md)).

### Changed

- Fix marks are deep blue, far from Cut's red for every kind of colour vision.
- Releases go through a pull request: `cargo xtask bump` makes a `release/vX.Y.Z` branch, and
  merging its PR tags the version and starts the release (still after your approval).

## 0.4.1 — 2026-12-12

The first release of 0.4: the `v0.4.0` tag was pushed before the version bump, so it
has no release. Everything below is new since 0.3.0.

### Added

- **Edit lens** (page menu or Ctrl+Shift+E; off, never edits): repeated and filter words, sentence-length bars, average and longest; English or French, guessed or set per device.
- An install guide for friends: which file, the one-time warnings, first start, sync and safety basics ([install](docs/guides/install.md)).
- **French typography** (Settings → Writing, per device, off by default): as you type, `"`
  becomes « guillemets » and `; : ! ?` get a no-break space before them (narrow U+202F
  inside guillemets and before `; ! ?`, U+00A0 before `:`). Times like 10:30 and web
  addresses are left alone; one undo keeps the plain character.
- Writing sprints: **Writing sprint…** in the page menu starts a 10, 15, 25 or 45 minute
  sprint. A small pill beside the word count shows the time left and the net words written
  (deletions count, never below zero); tap it to pause or stop. When time is up: "Sprint
  over: N words in M minutes", with **Again**. Nothing is stored; locking ends the sprint.
- Wiki details list the scenes naming a page (link, title, alias), with **Link** / **Link all**;
  **Names to look at** (Wiki) lists recurring names without a page: **Create page**, **Ignore** (WB-30).
- **Relationships** ("Iris, sister of, Maren"): both ways in Details, all in Wiki › Relationships (WB-28).
- **Story dates on your own calendar** (WB-27): name months, weekdays and years (Timeline › Calendar); give any page a date or range with a time of day in its details; the **Timeline** (binder bar) lists scenes in story order with the days between them, and a dated scene's details show its neighbours and the ages of linked characters ([ADR 0017](docs/adr/0017-story-dates-and-calendar.md)).
- **Read & mark** (WB-29): paginated reading, marks that never change the text, a revision queue ([ADR 0019](docs/adr/0019-reading-marks.md)).
- **Continuity** (Desk menu, or Timeline in the binder bar; WB-32): links to missing, trashed or conflict-copy pages, undated scenes, characters named after their death or before their birth, scenes dated before the one above (tag a scene `flashback` to allow it), and relationships with themselves or the trash. Each is "info" or "check", opens the right spot, and can be hidden until the vault locks.

### Changed

- Purging a page also removes its snapshots, on every device and on the remote. Each
  snapshot file is replaced by a marker that holds no writing, including snapshots taken
  on another device before it heard of the purge (WB-14,
  [ADR 0016](docs/adr/0016-snapshot-tombstones.md)).

### Fixed

- A newer vault format in the sync place is no longer missed when Dropbox refuses to
  describe its `vault.json` (for example `restricted_content`) or a synced folder cannot be
  looked into: only a genuine "not found" means no other format is there (WB-22).
- Menu items such as **Snapshot now**, **Freeze draft…**, **Focus mode** and **Move to
  trash** work again: the menu closed itself before the action ran.
- The × on tag, alias and sheet-link chips removes them again (saved and synced like any
  detail): the chip's enlarged touch area sat on top of it.
- `---`, `***` and `___` alone on a line show as a horizontal rule in the editor (the text
  stays as written), and `---` under a line no longer turns that line into a heading. The
  compiled manuscript puts a blank line before such a rule, so other tools agree.
- Right-click (or long press) on a link in the editor offers **Open link** and **Copy link**
  instead of the WebView's items, which did nothing. `[[links]]` open their page; web and mail
  links open in the browser or mail app (never `file:` or `javascript:` ones).
- A device can now let go of a vault: Settings → This device → **Forget this vault on this
  device** removes its copy and settings after you type "forget", warns first about changes
  that have not synced (or that it holds the only copy), and leaves the sync place alone.
  A restart then shows the welcome screen.

### Data safety

- Relationships are new files in `relations/`, never deleted; 0.3.0 skips them unchanged: update every device ([ADR 0018](docs/adr/0018-relationship-records.md)).
- Update every device: 0.3.0 and older cannot read a snapshot marker. They skip it and
  never write over it, but keep showing that snapshot until updated. Nothing else in
  the vault changes, and fixture `format-2-b` keeps this format open in every release.
- Story dates and the calendar are new optional keys: 0.3.0 keeps them through its edits and lists the calendar as a page "Story calendar" (leave it); a calendar changed on two devices at once keeps both versions; fixture `format-2-c`.
- Marks (`marks/`) are left alone by 0.3.0, which does not show or pass them on (`format-2-e`).

## 0.3.0 — 2026-12-07

### Added

- A shared Writer Aid Dropbox app: builds made with `WA_DROPBOX_APP_KEY` (a public key, set
  at build time) offer **Connect Dropbox** with no App key to create or paste. **Use my own
  Dropbox app** keeps the old way. Without the variable, the app asks for a key as before.
- Releases for every desktop: a Windows installer (`-setup.exe`, and an `.msi`), a macOS
  `.dmg` for Intel and Apple silicon, a Linux AppImage, and DEB and RPM for ARM Linux.
  Windows and macOS are not signed yet: each warns once at the first start ([what to
  click](docs/guides/releases.md#install-for-friends)). A by-hand **Package check**
  workflow builds the same packages before a tag.

### Changed

- Windows and macOS desktop: the code is ready for them and a CI workflow
  (`cross-platform.yml`, on every push to `main`) builds, lints and tests both. On Windows
  the app keeps its data in the local, never-roaming profile folder (`%LOCALAPPDATA%`).
- Devices linked with their own Dropbox app keep it after the update, and linking again
  uses it too. The Dropbox guide now covers connecting, your own app, and registering the
  shared app.

### Fixed

- Windows: creating a vault no longer fails (a folder cannot be locked there); a file held
  open by a virus scanner or sync client no longer fails a save at once; folder paths may
  start with `~\` or a drive letter; export and sync never write device names (`CON`) or
  streams (`a:b`); the dev scripts no longer need a Unix shell.
- Windows and macOS: checks that a folder lies outside the app's data and the sync folder
  ignore case, as those disks do.
- Exports never skip a file: a page named like a Windows device (`Con`, `Nul`, `Com1`…) is
  exported as `Con_.md` on every system; a name the system still refuses stops the export.
- `cookie` 0.18.3 (GHSA-8wcq-xq25-7fhm, medium); the affected private-cookie feature is not used.

## Older versions

0.1.0 to 0.2.1: [docs/changelog/0.1-0.2.md](docs/changelog/0.1-0.2.md).
