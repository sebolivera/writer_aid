# ADR 0006: Material Design 3 base with a custom "Ink" theme

- **Status:** accepted (2026-11-28)
- **Context:** A phone-first writing tool needs familiar touch patterns, but should feel like paper, not a dashboard.
- **Decision:** Material 3 components, spacing and motion form the base. The "Ink" theme overrides colours (generated from tokens, light/dark/system) and type: Literata for prose, Atkinson Hyperlegible Next for UI, Atkinson Hyperlegible Mono for code. Tokens live in `design/` and are checked by `cargo xtask tokens`.
- **Consequences:**
  - Accessible by default (hyperlegible faces, contrast checked in tokens).
  - Fonts are bundled, never fetched at runtime (no network from the WebView).
  - Editor font and size are user settings (WA-16).
- **Alternatives:** stock Material (generic); fully custom system (more work for a solo builder); Tailwind component kits (JS toolchain).
