# Roadmap

```mermaid
flowchart LR
    P0[0 Setup] --> P1[1 Skeleton & gates] --> P2[2 Core crates]
    P2 --> P3[3 App & UI] --> P4[4 Android] --> P5[5 Review loop] --> P6[6 Tour]
    P6 --> V2[v0.2 backlog]
```

| Phase | Content | Status |
|---|---|---|
| 0 Setup | Rust 1.100.0, pinned tools, Android SDK/NDK/emulator | done |
| 1 Skeleton & gates | Workspace, lints, budget, docs, API contract | done |
| 2 Core crates | domain, vault, sync, search, editor island, design tokens | done |
| 3 App & UI | workspace service, Tauri shell, Leptos screens | done |
| 4 Android | APK, hardening, emulator run | done |
| 5 Review loop | visual, docs, security, code-review agents | done |
| 6 Tour | slide deck with desktop + phone screenshots | done |
| 7 Real trial | desktop + phone joined through real Dropbox (2026-12-06) | done |

## Effort

Guesses for the open items, as Claude builds them; "+ you" means a step only the writer can
take (a device, an account, money).

| Size | Roughly | Example |
|---|---|---|
| S | One small PR; no change to stored data | WB-23 faster fixture gate |
| M | One or two PRs; maybe a setting or a device-owned file | WB-07 peek sheet |
| L | Several PRs; stored data or a new platform piece, with an independent review | WB-02 sealed inbox |
| XL | A project in parts, like the passphrase change (3 PRs, 5 reviews) | Story maps |

## Tiers

- [v0.1 — this build](backlog-v0.1.md)
- [v0.2 — next](backlog-v0.2.md)
- [Cross-platform — sharing with friends](backlog-cross-platform.md)
- [Later, maybe](backlog-later.md)
- [Rejected, with reasons](rejected.md)

## How we decided

Seven agents researched and debated the scope on 2026-11-28: three researchers
(stack, tooling, sync/crypto), three personas (novelist, worldbuilder, mobile & security)
and one skeptic who ranked everything. Their conclusions are in [research](../research/).
Decisions are recorded as [ADRs](../adr/).
