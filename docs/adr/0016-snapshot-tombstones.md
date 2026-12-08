# ADR 0016: Snapshot tombstones, the one exception to one writer per file

- **Status:** accepted (2026-12-08), for backlog item WB-14
- **Context:** Purging a page left its snapshots: full copies of its text, on every device
  and on the remote. Deleting them is not possible. A missing file is restored, never
  taken as a deletion, and only sync-tool conflict files are ever deleted
  ([ADR 0012](0012-missing-is-not-deleted.md)). Each snapshot file had one writer, the
  device that took it, and was never changed.
- **Decision:**
  - A snapshot file may hold a **marker** instead: `{"state": "gone", "id", "page",
    "deleted"}` plus unknown keys and the `lineage` stamp. It holds no label, details or
    text. A live snapshot is stored as before, without `state`. Any other `state` is a
    record of a newer version. This is additive: no new format, no new folder
    ([ADR 0014](0014-vault-format-2.md)).
  - **Who writes it:** any device that holds both a tombstone for page P and a live snapshot
    of P that it can read. It writes the marker when it purges P, and after every unlock
    and sync round for snapshots that arrived later or that a failed write left. Only the
    taker writes a live snapshot, once, as before.
  - **Why this is safe:**
    - It is written at most once per device. Nothing turns it back into a live snapshot:
      snapshot ids are random, and a stale live copy put back loses to the marker built on it.
    - It is built on the snapshot it replaces (lineage, [ADR 0013](0013-page-lineage.md)).
      So it replaces that snapshot everywhere without a copy.
    - Two devices writing it at once give two tombstones, which sync settles without a copy.
    - It is only written after a page tombstone, which always wins and is final.
    - A device that cannot read the snapshot file never writes over it.
    - A snapshot whose page is only missing (not synced yet) is never touched.
  - **Older builds (0.3.0 and before)** cannot parse a marker. They skip the file on
    unlock and never write over it. Sync leaves that path as it is ("not understood: both
    wait"), and no file is deleted or damaged. The snapshot stays in their memory until
    they are updated. A test with the 0.3.0 build on fixture `format-2-b` showed this.
- **Consequences:**
  - Purged text no longer survives in snapshots. Storage still never shrinks: markers stay.
  - Snapshot files now have more than one writer, but only for this marker. The
    [data model](../architecture/data-model.md) lists the exception.
  - Text written in a purged page's history elsewhere goes with it. A save to a purged page
    still becomes a conflict copy, which is a new page and keeps its own snapshots.
- **Alternatives:** deleting files (undone by sync, and against ADR 0012); a list of purged
  snapshots in each device file (needs every device's file to know what is safe to hide,
  and leaves the text on the remote); a new format (too much for an additive change).
