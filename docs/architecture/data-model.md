# Data model

Everything the writer makes is a **page**: scenes, chapters, character sheets, notes,
captures and even the templates that define kinds. Types live in `wa-domain`
([AGENTS](../../crates/domain/AGENTS.md)); `wa-vault` encrypts each record into its own file.

```mermaid
classDiagram
    class Page {
        +PageId id
        +PageMeta meta
        +String body
    }
    class PageMeta {
        +KindKey kind
        +String title
        +Option~PageId~ parent
        +Rank rank
        +Option~Status~ status
        +String synopsis
        +Vec~String~ tags
        +Vec~String~ aliases
        +fields : FieldKey to FieldValue
        +Option~TemplateSpec~ template
        +Timestamp created
        +Timestamp updated
        +Option~Timestamp~ trashed
        +Option~StoryDate~ story_date
        +Option~StoryCalendar~ calendar : calendar page only
        +extra : unknown keys, as in every type
    }
    class TemplateSpec {
        +KindKey kind
        +Behavior behavior
        +Vec~FieldDef~ fields
        +String icon
    }
    class FieldDef {
        +FieldKey key
        +String label
        +FieldType ty
        +String help
    }
    class PageRecord {
        <<enum>>
        Live(Page)
        Gone(Tombstone)
    }
    class Tombstone {
        +PageId id
        +Timestamp deleted
    }
    class Snapshot {
        +SnapshotId id
        +PageId page
        +String label
        +Timestamp taken
        +PageMeta meta
        +String body
    }
    class DeviceState {
        +DeviceId device
        +String name
        +days : DayKey to words
        +Option~BridgeNote~ bridge
        +Option~LastOpen~ last_open
    }
    PageRecord --> Page
    PageRecord --> Tombstone
    Page *-- PageMeta
    PageMeta o-- TemplateSpec : template pages only
    TemplateSpec *-- FieldDef
    PageMeta ..> Page : parent id
    Snapshot ..> Page : frozen copy of
```

## Kinds are pages

A kind is defined by a template page (`kind = "template"`, `meta.template` set). Pages
name their kind by a stable `KindKey`, so renaming "Characters" edits one page.
The template title is the plural label shown in lists; its body is the skeleton for new pages.

| Key | Template title | Behavior | Icon | Sheet fields |
|---|---|---|---|---|
| `book`, `part`, `chapter`, `scene` | Books, Parts, Chapters, Scenes | manuscript | `menu_book`, `bookmark`, `article`, `segment` | none |
| `character` | Characters | bible | `person` | role, age, home → place, groups, want, fear |
| `place` | Places | bible | `location_on` | region, people → character |
| `lore` | Lore | bible | `auto_stories` | category |
| `note` | Notes | note | `sticky_note_2` | none |
| `capture` | Inbox | capture | `inbox` | none |
| `calendar` | none: not a starter kind | note | none | none (`meta.calendar`) |
| `dictionary` | none: hidden everywhere | note | none | none (added spelling words in the body, [ADR 0022](../adr/0022-offline-spelling.md)) |
Story dates (`meta.story_date`, a day number) read through the story calendar, itself a page of kind `calendar` ([ADR 0017](../adr/0017-story-dates-and-calendar.md)).

## One writer per file

Sync works over dumb storage, so no file is ever edited by two devices for
different reasons ([ADR 0004](../adr/0004-one-file-per-page.md)).

| File | Holds | Who writes it |
|---|---|---|
| One per page, named by its id | `PageRecord`: the page, or its tombstone | Whoever edits that page; a move rewrites only the moved page |
| One per snapshot | `SnapshotRecord`: the snapshot, or its marker | The device that took it, once. The one exception: once its page is purged, any device may replace it by a marker built on it ([ADR 0016](../adr/0016-snapshot-tombstones.md)) |
| One per device | `DeviceState`: words per day, bridge note, last position, build, last seen, the key generation it writes in, its request to lock the others and its answer to one ([ADR 0020](../adr/0020-passphrase-change-and-rekey.md)) | That device only |
| One per relationship | `RelationRecord`: two page ids, a label each way ("mentor of" / "student of"), note, reserved start and end story days; or its marker | Whoever edits or removes it, settled like pages: lineage, then a copy flagged `conflict` ([ADR 0018](../adr/0018-relationship-records.md)) |
| One per mark, in `marks/` | `MarkRecord`: a reading mark (kind, note, anchor, done), or its marker | Any device, like a page: an edit not built on the other is kept as another mark ([ADR 0019](../adr/0019-reading-marks.md)) |
| `vault.json` | Vault id, profile, keyslots (no secrets in clear) | Any device changing the passphrase; if two change it at once, sync merges the keyslots and both passphrases work |

Tree order lives on the child (`parent` + `rank`), never in a list on the parent. Two devices editing the *same* page is the usual clash; sync keeps a conflict copy.
A mark's anchor (quote, 32 characters each side, offset) never touches the prose; text it cannot find, or finds in two equally good places, makes it *detached*: listed, never dropped.

## Links

All forms sit on one line; between the brackets there is no `[`, `]` or line break.

| Form | Meaning | Written by |
|---|---|---|
| `[[@<id>]]` | Page by id; survives renames | Editor (`[[` autocomplete) |
| `[[@<id>\|label]]` | Same, with custom text | Editor |
| `[[Title]]` | Page by title or alias, resolved when read | Typing by hand, imports |
| `[[Title\|label]]` | Same, with custom text | Typing by hand |

`<id>` is 26 lowercase Crockford base32 characters. A blank target or an invalid id makes the brackets plain text. Export rewrites id links to the exported file name.

## Rank rule

- A rank is a base-62 fraction written with `0-9A-Za-z` in ASCII order, so ranks compare as plain byte strings.
- A rank never ends with `0`: there is always room between two ranks, before the first and after the last.
- First child `V`; append bumps the first digit that can grow (`V` → `W`, `z` → `zV`); prepend lowers the first digit above `1` (`V` → `U`, `1` → `0V`); between two ranks takes the digit-wise midpoint (`V`, `W` → `VV`).
- Equal ranks (two devices inserting at once) sort by id.

## Trash and tombstones

- Trash is reversible: `meta.trashed` is set and the page syncs like any edit. Pages under a trashed page count as trashed too.
- Permanent deletion replaces the page with `PageRecord::Gone(Tombstone)`, so the
  deletion reaches every device instead of looking like a page not synced yet. Each of its
  snapshots, relationships and marks becomes a marker (`SnapshotRecord::Gone`,
  `RelationRecord::Gone`, `MarkRecord::Gone`), also late ones. A trashed page's relationships are only hidden.
- The app never deletes a vault file; sync restores a missing one ([ADR 0012](../adr/0012-missing-is-not-deleted.md)).
  A tombstone wins; text it is not built on becomes a copy (purging those: [sync](sync.md)).
- Each stored record has a `lineage` key naming the versions it is built on ([ADR 0013](../adr/0013-page-lineage.md)),
  not in the types above. A save to a page purged elsewhere goes into a new page tagged `conflict` (`Saved.moved_to`).

## Derived data never touches disk

Backlinks, word counts, loose ends (TK and `%%comments%%`), the binder tree, search indexes, weekly totals and where marks sit are rebuilt in RAM at unlock from pages and device files: pages store only what the writer typed or chose.

## Forward compatibility

Every stored struct keeps unknown keys in `extra` and writes them back; a record this version could not write back whole is never changed. Names stay. [Read the guide first](../guides/change-the-vault-format.md).
