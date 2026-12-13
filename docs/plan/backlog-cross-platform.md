# Backlog: cross-platform (sharing with friends)

Goal: friends on Windows, macOS, any Linux and Android can install Writer Aid, connect
Dropbox in one click and stay up to date. Decided 2026-12-07; signing costs decided later.

```mermaid
flowchart LR
    P1["1 Desktop everywhere"] --> P2["2 Dropbox for friends"] --> P3["3 In-app updates"] --> P4["4 iPhone (needs Apple fee)"]
```

The vault format is the same everywhere; golden fixtures run on every platform in CI.

## Phase 1: desktop everywhere

| ID | Item | Value | Effort |
|---|---|---|---|
| WX-01 | ✓ Port Unix-only code: file modes 0600/0700 (`cfg(unix)`; Windows relies on the per-user profile folder), paths, `~` expansion, data folders | Builds and behaves the same on Windows and macOS |  |
| WX-02 | ✓ CI: tests, clippy and golden fixtures on `windows-latest` and `macos-latest`. On every push to `main`, by hand, and on PRs labelled `cross-platform` (a run takes up to an hour) | Breakage found before a friend finds it |  |
| WX-03 | ✓ Release: Windows installer (NSIS `.exe`, and `.msi`), macOS universal `.dmg`, Linux AppImage (any distribution), Linux arm64 DEB/RPM | One download per friend |  |
| WX-04 | Manual trial on a Windows PC and a Mac: create, sync through Dropbox with Linux and Android, backup export/import | Proof, not hope | S + you |
| WX-05 | Signing (decide later): Windows through SignPath Foundation (free for open source, needs a public repository) or a paid certificate; macOS Developer ID + notarization ($99/year) | No "unknown app" warnings | M + you |

## Phase 2: Dropbox for friends

| ID | Item | Value | Effort |
|---|---|---|---|
| WX-10 | ✓ One shared Writer Aid Dropbox app built in (public app key, PKCE, no secret); "use my own app" stays as an advanced option | Friends click "Connect Dropbox", nothing else |  |
| WX-11 | Dropbox console: enable additional users (development apps allow up to 500), or apply for production | Friends' accounts may connect | S + you |
| WX-12 | ✓ Guides: install per platform, first-run, what the warnings mean | Friends manage alone |  |

## Phase 3: in-app updates

| ID | Item | Value | Effort |
|---|---|---|---|
| WX-20 | Tauri updater: signed update manifest on GitHub Releases; the app offers, never forces; the signing key lives in the `release` environment | Friends stay current | M |
| WX-21 | A newer vault format is never offered as an update until every platform's build reads it (ADR 0014 rules) | Nobody is locked out | S |

## Phase 4: iPhone (after the Apple fee)

| ID | Item | Value | Effort |
|---|---|---|---|
| WX-30 | iOS target (Tauri 2): data in the app container, privacy shield, no folder features | Friends with iPhones | XL + you |
| WX-31 | TestFlight distribution (needs the $99/year Apple membership and a Mac) | Installs that do not expire after 7 days | M + you |
