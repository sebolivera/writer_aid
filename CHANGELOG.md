# Changelog

Notable changes, newest first. Format: [Keep a Changelog](https://keepachangelog.com/en/1.1.0/);
versions follow [SemVer](https://semver.org/). A new vault format is always a major change
for the data, and gets its own folder ([ADR 0014](docs/adr/0014-vault-format-2.md)).

## Unreleased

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
- **Story dates on your own calendar** (WB-27): name months, weekdays and years (Timeline › Calendar); give any page a date or range with a time of day in its details; the **Timeline** (binder bar) lists scenes in story order with the days between them, and a dated scene's details show its neighbours and the ages of linked characters ([ADR 0017](docs/adr/0017-story-dates-and-calendar.md)).

### Changed

- Purging a page also removes its snapshots, on every device and on the remote. Each
  snapshot file is replaced by a marker that holds no writing, including snapshots taken
  on another device before it heard of the purge (WB-14,
  [ADR 0016](docs/adr/0016-snapshot-tombstones.md)).

### Fixed

- A newer vault format in the sync place is no longer missed when Dropbox refuses to
  describe its `vault.json` (for example `restricted_content`) or a synced folder cannot be
  looked into: only a genuine "not found" means no other format is there (WB-22).

### Data safety

- Update every device: 0.3.0 and older cannot read a snapshot marker. They skip it and
  never write over it, but keep showing that snapshot until updated. Nothing else in
  the vault changes, and fixture `format-2-b` keeps this format open in every release.
- Story dates and the calendar are new optional keys: 0.3.0 keeps them through its edits and lists the calendar as a page "Story calendar" (leave it); a calendar changed on two devices at once keeps both versions; fixture `format-2-c`.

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

## 0.2.1 — 2026-12-07

### Added

- Settings → About → Open-source licenses: the license notices of every library, font and
  icon the app ships, generated at each build (`cargo xtask licenses`).
- The desktop packages state their license and copyright.

### Changed

- The README explains how to install from Releases; a guide lists the GitHub settings for the
  public repository; the weekly dependency task only acts on Renovate's own pull requests.

## 0.2.0 — 2026-12-07

### Added

- Plain-text backup: export the whole vault, a page with everything under it, or chosen
  pages as Markdown with full metadata, snapshots and a manifest; import a backup back as
  new pages (desktop). The files are not encrypted; the app warns before both.

### Changed

- The Markdown export's front matter also carries `id`, `parent`, `rank`, `created`,
  `updated` and `writer-aid` (exact values); bodies get no added final newline.

### Fixed

- "Choose…" next to a folder field did nothing: the app now shows the folder picker itself
  (sync folder, joining, backup). Android no longer shows the button.
- Folder paths may start with `~/` (your home folder).

### Data safety

- The export layout is format 1 (`writer-aid-export.json`), with a golden fixture every
  release must import ([ADR 0015](docs/adr/0015-plaintext-backup-format.md)).

## 0.1.1 — 2026-12-07

The app itself is unchanged from 0.1.0, the version tried on real devices: this is the first
version published as a release.

### Added

- Release workflow: every version published on GitHub with RPM, DEB, an APK signed with
  the pinned key, and checksums (attestations once the repository is public);
  `cargo xtask bump`; a guide to going back to an older version.
- Renovate with a 14-day wait and a weekly dependency procedure; Dependabot version updates removed.

### Fixed

- CI runs on GitHub: a mistyped action pin, the UI build tool and runner disk space.

## 0.1.0 — 2026-12-06

First version for real writing, on desktop (Linux) and Android.

### Added

- Binder of chapters and scenes, wiki pages, character sheets, notes, templates.
- CodeMirror editor with loose ends (TK, comments), snapshots, draft freezes, bridge notes.
- Inbox for quick captures; fuzzy and full-text search; weekly stats.
- Encrypted vault (XChaCha20-Poly1305, Argon2id) with a 24-word recovery phrase.
- Sync through Dropbox (App folder) or a local folder, three-way, with conflict copies.
- Join an existing vault from a second device.
- Export to an Obsidian-style Markdown folder and a compiled manuscript.
- Android hardening: no backup, privacy shield, locked-down WebView.

### Data safety

- Vault format 2, kept under `v2/`; older builds never see or touch it.
- A missing file is never taken as a deletion; a wiped or unplugged sync place pauses sync.
- Unreadable or refused files are skipped and named, never deleted.
- Golden fixtures pin every released format; CI checks they are never changed.
