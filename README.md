# Writer Aid

A personal writing app for a hobby novelist: chapters, drafts, notes, character sheets and a wiki in one place, on **desktop Linux and Android**. It is built in Rust (Tauri 2 and Leptos) with a single TypeScript module for the editor. Everything you write is encrypted on your device before it is stored or synced, and nothing in the app uses AI.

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

## Quickstart

Needs Fedora/Nobara packages and Rust; see [getting started](docs/guides/getting-started.md).

```sh
cargo xtask setup          # tools and targets
cargo xtask demo           # UI in the browser with synthetic data
cd crates/app && cargo tauri dev   # desktop app
```

Sync with Dropbox: [Dropbox setup](docs/guides/dropbox-setup.md). Android: `cargo xtask android install` (uses `adb install -r`).

## Status

Version 0.1 is in progress. See the [roadmap](docs/plan/ROADMAP.md) and [backlog](docs/plan/backlog-v0.1.md). Version 0.2 items (biometric unlock, sealed inbox, WebDAV, and others) are listed in [backlog v0.2](docs/plan/backlog-v0.2.md).

## Screenshots

<!-- screenshots added after the tour -->

## Docs

| Need | Go to |
|---|---|
| Map of all docs | [docs/README.md](docs/README.md) |
| Why we chose X | [ADRs](docs/adr/) |
| Add a feature | [CONTRIBUTING](CONTRIBUTING.md) |
| Rules for AI agents | [AGENTS.md](AGENTS.md) |

Licensed MIT OR Apache-2.0.
