# ADR 0008: No AI inside the app

- **Status:** accepted (2026-11-28)
- **Context:** The product exists to keep a novelist's unpublished words private. Every unencrypted AI call, cloud grammar check or telemetry ping is a leak of that IP.
- **Decision:** No generative AI, no cloud spelling or grammar, no analytics. The WebView may not reach the network; only the Rust backend talks to the chosen remote. Any future assistance must be local-only and opt-in per page (not planned).
- **Consequences:**
  - Writing features stay deterministic and offline (edit lens, search, linting are later items).
  - Coding agents may build the app but never see real writing ([dev-vault fence](0009-dev-vault-fence.md)).
  - Rejected ideas are tracked in [rejected](../plan/rejected.md).
- **Alternatives:** cloud AI helper (leaks); local model (size, battery, scope creep).
