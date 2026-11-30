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
        +extra : unknown keys, kept as JSON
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

## One writer per file

Sync works over dumb storage, so no file is ever edited by two devices for
different reasons ([ADR 0004](../adr/0004-one-file-per-page.md)).

| File | Holds | Who writes it |
|---|---|---|
| One per page, named by its id | `PageRecord`: the page, or its tombstone | Whoever edits that page; a move rewrites only the moved page |
| One per snapshot | `Snapshot` | The device that took it, once; never changed |
| One per device | `DeviceState`: words per day, bridge note, last position | That device only |
| `vault.json` | Vault id, profile, keyslots (no secrets in clear) | Any device changing the passphrase; the last write wins and sync keeps the remote's on a clash |

Tree order lives on the child (`parent` + `rank`), never in a list on the parent.
Two devices editing the *same* page is the only clash; `wa-sync` keeps a conflict copy.

## Links

All forms sit on one line; between the brackets there is no `[`, `]` or line break.

| Form | Meaning | Written by |
|---|---|---|
| `[[@<id>]]` | Page by id; survives renames | Editor (`[[` autocomplete) |
| `[[@<id>\|label]]` | Same, with custom text | Editor |
| `[[Title]]` | Page by title or alias, resolved when read | Typing by hand, imports |
| `[[Title\|label]]` | Same, with custom text | Typing by hand |

`<id>` is 26 lowercase Crockford base32 characters. A blank target or an invalid id
makes the brackets plain text. Export rewrites id links to the exported file name.

## Rank rule

- A rank is a base-62 fraction written with `0-9A-Za-z` in ASCII order, so ranks
  compare as plain byte strings.
- A rank never ends with `0`: there is always room between two ranks, before the
  first and after the last.
- First child `V`; append bumps the first digit that can grow (`V` → `W`, `z` → `zV`);
  prepend lowers the first digit above `1` (`V` → `U`, `1` → `0V`); between two
  ranks takes the digit-wise midpoint (`V`, `W` → `VV`).
- Equal ranks (two devices inserting at once) sort by id.

## Trash and tombstones

- Trash is reversible: `meta.trashed` is set and the page syncs like any edit.
  Pages under a trashed page count as trashed too.
- Permanent deletion replaces the page with `PageRecord::Gone(Tombstone)`, so the
  deletion reaches every device instead of looking like a page not synced yet.

## Derived data never touches disk

Backlinks, word counts, loose ends (TK and `%%comments%%`), the binder tree, search
indexes and weekly totals are rebuilt in RAM at unlock from pages and device files.
Pages store only what the writer typed or chose.

## Forward compatibility

`PageMeta::extra` keeps keys written by a newer app version and writes them back
untouched. New fields get `#[serde(default)]`; on-disk names are never renamed.
