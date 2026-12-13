# The plain-text backup: export, import, and how to change it

The writer's escape hatch ([ADR 0015](../adr/0015-plaintext-backup-format.md)): every page
and snapshot as Markdown, readable in any editor, and importable back into a vault.
**The files are not encrypted.** The app writes them only where the writer chooses.

## For the writer

| Where | What |
|---|---|
| Settings › Export › Plain-text backup | The whole vault into a folder (new, empty, or an earlier export) |
| Binder › row menu › Export as plain text… | That page and everything under it |
| Settings › Export › Import a backup | A backup folder's pages added as new pages, at the top level |
| Binder › row menu › Import a backup here… | The same, with the top pages placed last inside that page |

Restoring a whole vault: create a new vault, then import the backup at the top level. The
new vault's own templates win over the backup's (named in the list of files left out).
Desktop only for now; Android needs folder access first (see below).

An export goes into a new or empty folder, or replaces an earlier export **of the same
scope** (whole vault over whole vault, the same part over itself). A part is never written
over a whole backup, nor the other way round: "this folder holds a different backup".

## Layout (format 1)

```text
backup/
├── writer-aid-export.json            manifest: "writer-aid-export": 1, version, date, scope, counts
├── writer-aid-marks.json             reading marks of the exported pages (only when there are any)
├── .writer-aid-export                files the app wrote (so a new export may replace them)
├── Manuscript/
│   └── 01 The Salt Road/
│       ├── 01 The Salt Road.md       folder note of a page with children
│       ├── 01 The Salt Road.snapshots/
│       │   └── 01 Draft 1.md         one file per snapshot, in taking order
│       └── 01 Arrival.md
├── Characters/Mira Vos.md            other pages by kind, named after the template
└── Templates/Characters.md
```

A page file:

```markdown
---
title: "Mira Vos"
kind: "character"
tags:
  - "crew"
home: "[[Port Haven]]"        readable sheet values (Obsidian shows these)
id: "0z3wfhy7rz3wfhy7rz3wfhy7rz"
parent: "…"                   only when the page has one
rank: "V"                     order among siblings
created: "2026-11-24T16:00:00.000Z"
updated: "2026-11-24T16:00:00.000Z"
writer-aid: {"fields":{…},"template":{…}}   exact values; what import reads for sheets
---
The body, with [[Port Haven]] and [[Bram Hollis|the captain]] links.
```

Values are JSON, which YAML reads the same way. A snapshot file has `snapshot-of` (its page's
id), `label`, `taken`, `id`, and `writer-aid: {"meta": …}` with the page's metadata then; it
has no `kind`, which is how it is told from a page. A sheet field whose key the export uses
(`title`, `id`, `snapshot-of`, … or anything starting `field-`) is shown as `field-<key>`.
A story date and the story calendar travel in that line's `meta`, where 0.3.0 kept unknown
keys, under `story_date` and `calendar` ([ADR 0017](../adr/0017-story-dates-and-calendar.md)).

Reading marks (0.5 and later) sit in `writer-aid-marks.json`: `{"marks": [...]}`, each with
its old `id` and `page`, `kind`, `note`, `anchor` (`quote`, `prefix`, `suffix`, `offset`),
`created`, `updated`, `done` (ISO 8601 UTC) and `conflict`. Import gives them new ids on the
new pages and drops those of pages left out; a mark it cannot read is named once.

**Editing a backup by hand:** edit title, tags, aliases, synopsis, status and body freely
(a byte order mark, CRLF lines and one-line lists like `tags: [a, "b, c"]` are fine). Sheet
field values come from the `writer-aid` line: the readable `home: "[[Port Haven]]"` lines
are for other apps and are ignored on import.

## What import does

```mermaid
flowchart TD
    F["folder: *.md + manifest"] --> R["app: read (hidden, links, non-.md passed over)"]
    R --> P["domain: read_backup — one record per file, or skipped with a reason"]
    P --> T{"manifest missing, damaged or newer than 1?"}
    T -- yes --> X["refused, nothing written"]
    T -- no --> W["workspace: drop templates the vault has, new ids, rebind links"]
    W --> S["write parents first, then snapshots; one encrypted file per page"]
```

| Rule | Where it is tested |
|---|---|
| Nothing existing changes; new ids; structure kept | `wa-workspace` `tests/backup.rs` |
| Export → import into an empty vault → export gives the same files but the ids | `tests/backup_props.rs` |
| Every key read back exactly; bad files named | `wa-domain` `tests/backup.rs` |
| Every released export fixture imports whole | `wa-app` `tests/golden/export.rs` |
| No plain text in the app's folder | `wa-app` `tests/import.rs` |

Limits: 20,000 files, 16 MiB a file, 512 MiB in all, 32 folders deep. A parent cycle (a
hand edit) is cut at its first file, which becomes a top page. Of two templates for one
kind, the first file by path is kept and the other named.

Known losses: trashed pages are not exported; body links to pages outside an exported part
become plain text; sheet links to pages the vault does not hold are dropped on import.

**An import cut short** (a failed write, the app closed) keeps the whole pages it wrote,
parents first. Importing again adds everything again, beside them: look for the report's
first page and the pages after it, and delete the partial copy before retrying.

## Change the export format

Treat it like the vault format ([guide](change-the-vault-format.md)), with smaller stakes:

- **Additive** (keeps format 1): a new optional front matter key or manifest key that older
  readers may ignore. Readers must keep ignoring keys they do not know.
- **Format 2**: renaming or removing a key, changing a value's meaning, or another layout.
  Raise `EXPORT_FORMAT`, keep reading format 1, and write an ADR.
- After either: update `crates/domain/tests/snapshots/` (`INSTA_UPDATE=always cargo test -p
  wa-domain --test export`, review the diff) and add a fixture.

### Add an export fixture

Fixtures are only ever added, never changed or removed.

```sh
WA_NEW_GOLDEN=export-1-b cargo test -p wa-app --lib golden::export::add -- --ignored
cargo test -p wa-app --lib golden   # tells the pin to add to RELEASED in tests/golden.rs
cargo xtask fixtures                # after the commit that adds files, manifest lines and pin
```

The fixture is the demo world (made-up text) with two snapshots. Names start with `export-`;
vault fixtures start with `format-`, and only those are opened as vaults.

## Android

`export.to_folder` and `import.from_folder` answer `Unsupported` on Android: the app has
no folder paths there. It would need the Storage Access Framework: a Kotlin plugin calling
`ACTION_OPEN_DOCUMENT_TREE`, keeping the tree URI permission, and walking or writing
`DocumentFile`s for Rust (content URIs, not paths). The Rust side would then pass files to
`export.backup` / `import.files`, which already work in memory.
