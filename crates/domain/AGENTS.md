# wa-domain — pure data model

Plain types and pure functions shared by every other crate. No files, no network,
no clock: callers pass `now` / `today` in. The only outside call is the OS random
source behind `Id::random` (and so `starter_templates`). Read the
[data model](../../docs/architecture/data-model.md) first.

Stored types follow [the format guide](../../docs/guides/change-the-vault-format.md): each struct
has `extra`, and `tests/round_trip.rs` covers every type.

## Map

| File | What lives there |
|---|---|
| `ids.rs` | `Id<K>`: random 128-bit ids, 26 lowercase Crockford base32 characters |
| `time.rs` | `Timestamp` (ms, UTC) and `DayKey` (local day, Monday-based weeks) |
| `slug.rs` | `KindKey`, `FieldKey`: validated, never-renamed keys |
| `kind.rs` | `TemplateSpec`, `FieldDef`, `FieldType`, `Behavior`, `builtin` keys, `template_for` |
| `page.rs` | `Page`, `PageMeta` (unknown keys kept in `extra`), `FieldValue`, `Status`, `PageRecord`, `Tombstone` |
| `rank.rs` | Fractional `Rank` (tests in `rank/tests.rs`) |
| `links.rs` | `find_links`, `link_markup` |
| `markers.rs` | `loose_ends` (TK, `%%comments%%`), `strip_comments` |
| `words.rs` | `count_words` |
| `mentions.rs` | `find_mentions` (names as plain text), `link_spans` (turn them into id links) |
| `names.rs`, `names/` | `harvest_names`: recurring capitalised names (`scan` reads runs, `stop` the EN/FR stop lists) |
| `device.rs`, `stats.rs` | `DeviceState` (`build`, `seen`), `latest_bridge`, `week_summary` |
| `device/lock.rs` | `LockRequest`, `LockAck`, `LockOrder` (epoch, then device id), `lock_due`, `next_lock_epoch` (epochs over `MAX_EPOCH_JUMP` above the others' ignored), `answered` ([ADR 0020](../../docs/adr/0020-passphrase-change-and-rekey.md)) |
| `mark.rs`, `mark/anchor.rs` | `MarkRecord` (live, or `"state": "gone"`), `Mark`, `MarkKind`; `Anchor::around`/`locate` (quote, 32 characters each side, offset; `None` = detached) ([ADR 0019](../../docs/adr/0019-reading-marks.md)) |
| `relation.rs` | `Relation` (two pages, a label each way, note, reserved `start`/`end` story days), `RelationRecord` (`state` live or gone), `RelationTombstone`, `RELATION_PAIRS` ([ADR 0018](../../docs/adr/0018-relationship-records.md)) |
| `snapshot.rs` | `Snapshot`; `SnapshotRecord` (live without `state`, or `"state": "gone"`), `SnapshotTombstone` ([ADR 0016](../../docs/adr/0016-snapshot-tombstones.md)) |
| `starter.rs` | `starter_templates`: the nine built-in template pages (tests in `starter/tests.rs`) |
| `export.rs`, `export/` | `export_markdown`, `export_backup` / `export_backup_marked` (`tree` scopes, `paths`, `front`, `snapshots`, `manifest`, `data`, `yaml`, `marks`: `writer-aid-marks.json`) and `compile_manuscript` |
| `import.rs`, `import/` | `read_backup` (`front` parser, `read`; the manifest's format number on its own; the marks file) and `rebind` (`links`: names back to id links, new ids; `cycles`: parent cycles cut), `rebind_marks` |
| `calendar.rs`, `story_date.rs` | `StoryCalendar` (day number ↔ `CalendarDate`, names, ages; tests in `calendar/tests.rs`), `StoryDate`/`StoryMoment`, `minutes` ([ADR 0017](../../docs/adr/0017-story-dates-and-calendar.md)) |
| `time/iso.rs` | `Timestamp::to_iso` / `parse_iso` (UTC, years 0–9999) |

## Contracts other crates rely on

- `Rank::between(low, high)`: strictly between; `None` = open end; equal or reversed
  bounds give a rank after `low` (so the workspace unties equal sibling ranks before inserting
  among them). Appends and prepends grow one character per ~30 inserts.
- `find_links`: single-line `[[…]]` without `[`/`]` inside; byte offsets; malformed
  brackets are plain text. `link_markup` drops `[`, `]`, `|` and line breaks from labels.
- `loose_ends`: whole-word uppercase `TK` (text = trimmed line) and `%%…%%` comments
  (multi-line, an unclosed one runs to the end). A TK inside a comment is not listed twice.
- `count_words`: Unicode word bounds holding a letter or digit; comments skipped; id
  links count their label only, title links their label or title.
- `find_mentions`: whole words only, case as written (a lowercase name may also start with a
  capital); `Iris's`/`Iris’` and French elisions (`l’`, `d’`, `qu’`…) count, `O’Neill`,
  `Jean-Iris` and text inside links do not; the longest name wins an overlap.
  `link_spans` writes `[[@id|text]]` with any `'s` inside the label, so words count the same.
- `harvest_names`: runs of ≤ 4 capitalised words on a line, outer stop words dropped, headings
  and all-caps skipped; a name seen only at sentence starts, or known (title, alias, or a
  word of one), is left out. Ranked by count, then bodies, then name.
- `template_for(pages, kind)` returns the template **page** (title = plural label,
  body = skeleton for new pages, `meta.template` = spec); live beats trashed.
- `StoryCalendar::date` and `day` are inverses for every usable calendar (property tests);
  a calendar with a `problem()` or without months reads plain "Day N", never fails.
- `week_summary`: all devices summed, Monday to `today`; later days are ignored.
- The backup is a stored format ([ADR 0015](../../docs/adr/0015-plaintext-backup-format.md)):
  `export_backup` → `read_backup` → `rebind` with the same ids gives every live page and
  snapshot back exactly (`tests/backup.rs`). Front matter keys are forever, like serde names.
- `export_markdown`: layout is documented at the top of `export.rs`; links point at
  file names, which are unique across the export. `compile_manuscript`: book `#`,
  part `##`, chapter `###`, `* * *` between scenes, comments dropped, links as text.

## Rules for editing

- On-disk names are forever: serde field names, enum tags, `builtin` keys and field
  keys of the starter templates. Add fields with `#[serde(default)]`; never remove one.
- `PageMeta::extra` must keep round-tripping unknown keys (test in `page.rs`).
- Nothing derived (backlinks, counts, loose ends, indexes) gets stored on a page.
- Text positions are UTF-8 byte offsets; read with `str::get`, never slice.
- Icons are Material Symbols names; the design agent ships exactly the nine in `starter.rs`.

## Recipe: add a built-in kind

1. Add its key to `kind::builtin`.
2. Add a row to `STARTERS` in `starter.rs` (plural title, behavior, icon, skeleton body)
   and its sheet fields in `fields`.
3. Extend `starter/tests.rs` and the kinds table in the data model doc.
4. Existing vaults do not get it: templates are ordinary pages created at vault creation.

## Tests

- Unit tests next to the code; proptest for ranks, links and markers.
- Export snapshots: `tests/export.rs` on a synthetic vault, snapshots in `tests/snapshots/`.
  After an intended change run `INSTA_UPDATE=always cargo test -p wa-domain --test export`
  and review the snapshot diff before committing.
