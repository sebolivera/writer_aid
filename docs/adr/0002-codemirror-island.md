# ADR 0002: CodeMirror 6 as the one TypeScript island

- **Status:** accepted (2026-11-28)
- **Context:** A prose editor must handle IME composition, selection handles and soft keyboards. No mature Rust/WASM editor exists (best candidate: `kode-leptos`, 0.2 alpha, 4 stars).
- **Decision:** `editor/` holds a small CodeMirror 6 module bundled with esbuild, driven from Leptos through typed wasm-bindgen bindings. It is the only non-Rust code in the repo. It owns no data: Rust sends text in and receives changes out.
- **Consequences:**
  - Best-in-class text input on Android and desktop, TK and `%%comment%%` styling via Lezer.
  - npm supply chain exists, so npm gets the same 14-day rule (`min-release-age=14`) and a lockfile.
  - CodeMirror fixes Android IME bugs often; keep `EditorView.EDIT_CONTEXT = false` as a fallback switch.
  - The repository moved to code.haverbeke.berlin; vet from the npm tarball.
- **Alternatives:** `<textarea>` only (no marks, no autocomplete); a Rust editor (immature); ProseMirror/Tiptap (rich-text model, heavier).
- **Details:** [research](../research/2026-11-stack.md).
