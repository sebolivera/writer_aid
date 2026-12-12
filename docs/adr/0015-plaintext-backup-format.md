# ADR 0015: The plain-text backup is a stored format

- **Status:** accepted (2026-12-07)
- **Context:** The writer wants an escape hatch for the day the encrypted vault cannot be
  opened, and accepts that it is plain text on disk. The Markdown export already existed for
  Obsidian; it lost ids, order ties, sheet types, snapshots and unknown keys, so it could
  not be read back. Once an export can be imported, old exports are stored data like vaults.
- **Decision:**
  - One layout for both uses: the Obsidian folders and `[[name]]` links stay, and each page's
    front matter also carries `id`, `parent`, `rank`, `created`, `updated` (ISO 8601 UTC) and
    `writer-aid`, one line of JSON with the exact sheet values, template and unknown keys.
    Bodies are written as stored (no newline added). Snapshots go to
    `<page folder>/<page name>.snapshots/NN label.md`. A manifest `writer-aid-export.json`
    holds `"writer-aid-export": 1`, the app version, the date, the scope and the counts.
  - Reading marks ([ADR 0019](0019-reading-marks.md), added in 0.5): live marks of the
    exported pages go to `writer-aid-marks.json` beside the manifest, which counts them in
    `marks`; no marks, no file. Readers before 0.5 pass over it (not Markdown).
  - Scopes: the whole vault, a page with everything under it, or chosen pages. Trashed pages
    are never exported. Body links to pages left out become plain text, as before.
  - Import never changes or deletes anything: every page gets a new id (drawn in the same
    order as the old ones, so ties broken by id stay), parents and links follow, top pages go
    last under the chosen parent (manuscript pages) or at the top level. A template for a kind
    the vault already has is left out and named. Bad files are skipped and named; each page
    is one write; a backup with a missing, damaged or newer manifest is refused whole.
  - An export replaces only an earlier export of the same scope. Plain text exists only in
    the folder the writer picks, outside the app's data and sync folders. Import reads it into memory and stores pages encrypted. Logs say counts only.
  - **Fixtures:** `crates/app/fixtures/golden/export-*` hold exports of a release (demo world,
    made-up text), pinned in `RELEASED` and guarded by `cargo xtask fixtures` like vaults.
    Every release must import each of them whole.
- **Changing it:** a new optional front matter key or manifest key is additive. Anything a
  format 1 reader would get wrong (a renamed key, another layout, a changed meaning) is
  format 2: raise `EXPORT_FORMAT`, keep reading 1, add a fixture. See
  [the guide](../guides/plaintext-backup.md).
- **Consequences:** exports are bigger and show ids to Obsidian users; a trashed template's
  kind folder name is lost; links from a part to the rest of the vault become text.
- **Alternatives:** a JSON dump (lossless, but useless in another editor); keeping the old
  export and adding a second format (two writers to keep in step); keeping ids on import
  (collides with the vault's own pages, tombstones and synced copies).
