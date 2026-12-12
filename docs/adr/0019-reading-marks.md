# ADR 0019: Reading marks, a record kind of their own

- **Status:** accepted (2026-12-08), for backlog item WB-29
- **Context:** While reading, the writer marks passages (Fix, Cut, Check fact, Idea, Good)
  with an optional note, and works through them later in a revision queue. Writing the marks
  into the prose (as `%%comments%%`) would change the text, its word counts and its
  snapshots, and would make every mark a page conflict.
- **Decision:**
  - A mark is a **separate record** in its own folder, `marks/<id>.wa`, encrypted like every
    object (envelope kind 6), with a lineage stamp ([ADR 0013](0013-page-lineage.md)).
    `MarkRecord` is `{"state": "live", id, page, kind, note, anchor, created, updated,
    done, conflict}` (`conflict` only when true) or a marker `{"state": "gone", id, page, deleted}` that holds no writing. Every
    struct keeps unknown keys; an unknown `kind` or `state` is a record of a newer version.
  - **Anchor:** the quoted text, up to 32 characters before and after it, and its byte
    offset when made. Of the places holding the quote, the one whose surroundings match the
    most context wins, then the one nearest the old offset. If the quote is nowhere, found
    more than 10 000 times, or two places are equally good, the mark is **detached** (never a guess): still listed in the queue, never dropped. The prose is never changed.
  - **Done** keeps the mark with a `done` time; the queue hides it under a filter.
    **Delete** writes the marker, never a file deletion ([ADR 0012](0012-missing-is-not-deleted.md)).
  - **Purge:** purging a page replaces each of its live marks by a marker built on it, as
    snapshots are ([ADR 0016](0016-snapshot-tombstones.md)); after every unlock and round,
    marks that arrived later go the same way, but only those not changed after the purge:
    a newer one is kept as a conflict instead. A marker that fails never stops the purge;
    the sweep writes it later.
- **Two devices:** any device may edit any mark, so a mark file has many writers, like a
  page. Lineage proves which version is built on which. An edit not proven to be built on
  the other version is **kept as another mark** with an id from the version (the same on
  every device), as page copies are: both notes stay. A marker wins over a live version, and
  the live version it is not built on is kept as another mark, so an edit made while the mark
  was deleted elsewhere survives. Two markers settle without a copy. A kept mark has
  `conflict: true`: it counts in the conflict badge until done or deleted, and is **never
  swept**, even when its page was purged meanwhile; the queue then lists it as "page deleted".
- **Older builds:** additive change, no new format ([ADR 0014](0014-vault-format-2.md)).
  0.3.0 and older do not know `marks/`: their listing, sync layout and conflict-file cleanup
  only cover `pages`, `snapshots` and `devices`. Run from commit `ce87fcf` outside the repo
  against fixture `format-2-e` (a synced folder and the in-memory Dropbox stand-in, each joined,
  edited and synced three times; a working copy recovered with the words, edited, relocked), it left every mark file
  byte for byte, a sync-tool conflict file of a mark included. It counted one unreadable
  record, the fixture's snapshot marker ([ADR 0016](0016-snapshot-tombstones.md)), and no
  mark. It neither shows nor syncs marks: a device on 0.3.0 does not pass them on. That run
  used kind 5; marks took 6 when relationships ([ADR 0018](0018-relationship-records.md))
  took 5 first, before `format-2-e` was released. 0.3.0 never opens `marks/`, so the byte
  changes nothing for it.
- **Consequences:**
  - Marks never touch text, counts, snapshots or the Markdown export. Since 0.5 the
    plain-text backup holds them in `writer-aid-marks.json` (additive to format 1,
    [ADR 0015](0015-plaintext-backup-format.md)); the editor shows them as decorations.
  - Storage never shrinks: markers stay. A detached mark can be deleted by the writer.
  - Update every device: marks made on a new build only reach devices that are updated.
- **Alternatives:** comments in the prose (changes the text); marks inside `PageMeta`
  (every mark a page conflict, and snapshots copy them); one list per device (needs every
  device's file to agree on deletions).
