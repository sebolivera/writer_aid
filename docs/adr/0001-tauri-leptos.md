# ADR 0001: Tauri 2 shell with a Leptos 0.8 CSR UI

- **Status:** accepted (2026-11-28)
- **Context:** One codebase for desktop Linux and Android, written in Rust by someone with a few months of Rust.
- **Decision:** Tauri 2.12 (pinned to the newest version at least 14 days old) hosts a Leptos 0.8 client-side-rendered UI built with Trunk. The UI talks to Rust through one typed `call` command ([overview](../architecture/overview.md)).
- **Consequences:**
  - Official, permission-scoped Android plugins (biometric, haptics, store) and an audited IPC model.
  - Two compile targets (native, wasm32), Trunk toolchain, an IPC boundary.
  - Android WebView keyboard and inset quirks need a small Kotlin shim ([ADR 0010](0010-android-hardening.md)).
  - Stay off Tauri 3 (alpha) and Leptos 0.9 (rc) until stable and 14 days old; avoid runtime-specific Tauri APIs to keep migration cheap.
- **Alternatives:** Dioxus 0.7 (no WASM split, but weaker Android APIs, no ACL-style IPC, more churn); native Android Kotlin app (second language, second codebase).
- **Details:** [research](../research/2026-11-stack.md).
