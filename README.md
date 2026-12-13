# Writer Aid

A personal writing app for a hobby novelist: chapters, drafts, notes, character sheets and a wiki in one place, on **Windows, macOS, Linux and Android**. It is built in Rust (Tauri 2 and Leptos) with a single TypeScript module for the editor. Everything you write is encrypted on your device before it is stored or synced, and nothing in the app uses AI.

> **Your words stay yours**
>
> - End-to-end encrypted: XChaCha20-Poly1305, Argon2id passphrase, 24-word recovery phrase.
> - Opaque storage: one file per page with a random name, padded; no titles or structure outside the vault.
> - Plaintext only in memory; no analytics; the editor view has no network access.
> - No AI, no cloud grammar, no telemetry. Ever. ([why](docs/adr/0008-no-ai-in-app.md))

## Architecture

```mermaid
flowchart LR
    UI["Leptos UI + CodeMirror"] -->|"typed calls"| App["Tauri app"]
    App --> WS["Workspace"]
    WS --> V["Encrypted vault on disk"]
    V --> S["Sync engine"]
    S --> D["Dropbox App folder"]
    S --> F["Local folder (Syncthing)"]
```

More: [architecture overview](docs/architecture/overview.md), [threat model](docs/security/threat-model.md).

## Install

From [Releases](https://github.com/trucs-et-machins/Writer-Aid/releases): the `-setup.exe`
(Windows), the `.dmg` (macOS), the RPM (Fedora, Nobara), DEB (Debian, Ubuntu) or AppImage
(any Linux), or the APK (Android). Windows and macOS warn once at the first start (the
app is not signed yet): [what to click](docs/guides/releases.md#install-for-friends).
On Linux, check the download:

```sh
sha256sum --check --ignore-missing SHA256SUMS
```

Sync needs a free Dropbox account ([setup](docs/guides/dropbox-setup.md)) or a folder you
sync yourself (Syncthing). Going back to an older version: [releases](docs/guides/releases.md).

Step-by-step for friends: [docs/guides/install.md](docs/guides/install.md).

## Build from source

Written for Fedora/Nobara packages (other distributions: adapt the package names) and Rust;
see [getting started](docs/guides/getting-started.md).

```sh
cargo xtask setup          # tools and targets
cargo xtask demo           # UI in the browser with synthetic data
cd crates/app && cargo tauri dev   # desktop app
```

Sync with Dropbox: [Dropbox setup](docs/guides/dropbox-setup.md). Android: [build, sign, install](docs/guides/android.md).

## Status

A personal project, built for one writer and used for real writing: version 0.3, synced
through Dropbox, with a plain-text backup. Used daily on Linux and Android; Windows and macOS
pass every test but are new, and their builds are not signed yet. Expect rough edges.
What came first: [roadmap](docs/plan/ROADMAP.md) and [backlog](docs/plan/backlog-v0.1.md);
ideas for later (biometric unlock, sealed inbox, WebDAV…): [next backlog](docs/plan/backlog-v0.2.md).

Bug reports and ideas are welcome as issues. Please open an issue before a pull request:
features outside the author's own writing needs may be declined.

## Screenshots

| Desktop | Phone |
|---|---|
| ![A scene open in the editor, with the binder and details](docs/tour/img/page-light-desktop.png) | ![The desk in dark mode: bridge note, week, inbox](docs/tour/img/desk-dark-phone.png) |

The full tour, with every screen: [docs/tour/index.html](docs/tour/index.html). All text shown is demo data.

## Docs

| Need | Go to |
|---|---|
| Map of all docs | [docs/README.md](docs/README.md) |
| Why we chose X | [ADRs](docs/adr/) |
| Add a feature | [CONTRIBUTING](CONTRIBUTING.md) |
| Rules for AI agents | [AGENTS.md](AGENTS.md) |
| What changed | [CHANGELOG](CHANGELOG.md) |

Licensed under either of [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE), at your option.
