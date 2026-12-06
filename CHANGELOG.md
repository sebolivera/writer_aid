# Changelog

Notable changes, newest first. Format: [Keep a Changelog](https://keepachangelog.com/en/1.1.0/);
versions follow [SemVer](https://semver.org/). A new vault format is always a major change
for the data, and gets its own folder ([ADR 0014](docs/adr/0014-vault-format-2.md)).

## [Unreleased]

## [0.1.0] — 2026-12-06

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

[Unreleased]: #unreleased
[0.1.0]: #010--2026-12-06
